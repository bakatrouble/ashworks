//! Sibling `.mxml` document classes as merged component views.
//!
//! Java compiles a sibling `.mxml` superclass to a real class
//! whose traits the type table reads exactly like an `.as`
//! sibling's (`CompilerAPI.findDefinition` pulls the `.mxml`
//! source, `CompilerAPI.java:3230-3268`; the superclass view comes
//! from `getClassInfo`/`analyzeClass`,
//! `InterfaceCompiler.java:295-301,774-786`). The generated
//! document class carries the `.mxml` document's Script members
//! and `[Bindable]` id variables, so the fold synthesizes that
//! class as ActionScript — script bodies verbatim, imports
//! hoisted to the synthetic package, one `public var` per id —
//! and lets the ordinary `.as` merge/resolve machinery read it.
//! External `<fx:Script source="…">` companions are out of scope
//! (their bodies never enter the generated class text here);
//! `<fx:Private>` subtrees are skipped like the reference scanner
//! (`MxmlScanner.java:300-313`), and inline-component subtrees are
//! separate units (`InterfaceCompiler.java:1418-1473`) whose own
//! scripts/ids never become superclass members.

use std::collections::HashMap;

use ash_ast::as3::ast::{
    Attrs, ClassDef, Import, ImportPath, Package, PackageItem, Program, Stmt, StmtKind, TypeRef,
    VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_mxml::dom::{Attribute, Node, Tag};
use ash_mxml::r#gen::{is_valid_identifier, resolve_tag_class, service_tag};
use ash_print::as3::{PrintOptions, print_program};

/// Synthesized superclass form of one sibling `.mxml` document:
/// the AS text of its generated class plus the resolved root
/// base/interfaces (dotted) for the chain walk.
pub(super) struct MxmlSuperclass {
    pub text: String,
    pub base: Option<String>,
    pub interfaces: Vec<String>,
}

fn attr_value<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Root base class (dotted) of a document: package-form and
/// bare-`*` namespaces concatenate (`NameMappings.java:81-101`),
/// framework namespaces read the manifest table — the same name
/// the generator resolves (see `frame_factory`).
fn root_base_qname(tag: &Tag) -> Option<String> {
    crate::resolve::component_qname(
        &tag.namespace,
        &tag.local,
        &crate::resolve::NamespaceManifests::empty(),
    )
    .or_else(|| resolve_tag_class(tag, None))
}

/// Record one `<... id="…">` element as a typed member variable.
fn record_id(ty: String, attributes: &[Attribute], ids: &mut Vec<(String, String)>) {
    if let Some(id) = attr_value(attributes, "id")
        && is_valid_identifier(id)
    {
        ids.push((id.to_string(), ty));
    }
}

fn tag_member_type(tag: &Tag) -> String {
    resolve_tag_class(tag, None).unwrap_or_else(|| "*".to_string())
}

/// Collect Script bodies and id members in document order.
/// `is_root` suppresses the root element's own `id` (never a
/// member of the generated class).
fn collect(node: &Node, is_root: bool, scripts: &mut Vec<String>, ids: &mut Vec<(String, String)>) {
    match node {
        Node::Script {
            attributes, text, ..
        } => {
            // External-script companions stay out of scope.
            if attr_value(attributes, "source").is_none() && !text.trim().is_empty() {
                scripts.push(text.clone());
            }
        }
        Node::InlineComponent { attributes, .. } => {
            // Separate unit; the element itself is a `Class` member.
            if let Some(key) =
                attr_value(attributes, "className").or_else(|| attr_value(attributes, "id"))
                && is_valid_identifier(key)
            {
                ids.push((key.to_string(), "Class".to_string()));
            }
        }
        Node::Application {
            tag,
            attributes,
            children,
        }
        | Node::Component {
            tag,
            attributes,
            children,
        }
        | Node::Anonymous {
            tag,
            attributes,
            children,
        } => {
            if !is_root {
                record_id(tag_member_type(tag), attributes, ids);
            }
            for child in children {
                collect(child, false, scripts, ids);
            }
        }
        Node::Primitive {
            kind, attributes, ..
        } => record_id(kind.as_str().to_string(), attributes, ids),
        Node::HttpService {
            attributes,
            children,
            line,
        } => {
            record_id(service_member_type("HTTPService", *line), attributes, ids);
            collect_children(children, scripts, ids);
        }
        Node::RemoteObject {
            attributes,
            children,
            line,
        } => {
            record_id(service_member_type("RemoteObject", *line), attributes, ids);
            collect_children(children, scripts, ids);
        }
        Node::WebService {
            attributes,
            children,
            line,
        } => {
            record_id(service_member_type("WebService", *line), attributes, ids);
            collect_children(children, scripts, ids);
        }
        Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::Request { children, .. } => collect_children(children, scripts, ids),
        // Scanner-skipped `Private` subtrees, library
        // `Definition`s (separate units), and leaf nodes.
        Node::Private { .. }
        | Node::Definition { .. }
        | Node::Style { .. }
        | Node::Metadata { .. }
        | Node::Binding { .. }
        | Node::Text(_) => {}
    }
}

fn collect_children(children: &[Node], scripts: &mut Vec<String>, ids: &mut Vec<(String, String)>) {
    for child in children {
        collect(child, false, scripts, ids);
    }
}

fn service_member_type(local: &str, line: u32) -> String {
    let tag = service_tag(local, line);
    resolve_tag_class(&tag, None).unwrap_or_else(|| "*".to_string())
}

/// Split one Script body into hoisted import paths and the member
/// text that stays inside the synthesized class.
fn split_script_text(body: &str, imports: &mut Vec<String>, members: &mut Vec<String>) {
    let mut kept: Vec<&str> = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("import ")
            && let Some(path) = rest.trim().strip_suffix(';')
            && !path.contains(char::is_whitespace)
        {
            if !imports.iter().any(|known| known == path) {
                imports.push(path.to_string());
            }
        } else {
            kept.push(line);
        }
    }
    members.push(kept.join("\n"));
}

/// Resolve one root `implements="…"` name inside the document:
/// explicit script import, then the document package, bare last.
fn resolve_interface(name: &str, package: &str, imports: &HashMap<String, String>) -> String {
    if name.contains('.') {
        return name.to_string();
    }
    if let Some(qname) = imports.get(name) {
        return qname.clone();
    }
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

/// Synthesize the generated-class AS text of the `.mxml` document
/// at `location` when it defines `canonical` (dotted): package
/// from the canonical prefix, class name from the file stem.
pub(super) fn mxml_superclass(location: &str, canonical: &str) -> Option<MxmlSuperclass> {
    let text = std::fs::read_to_string(location).ok()?;
    let doc = ash_mxml::parser::parse(&text).ok()?;
    let stem = std::path::Path::new(location)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())?;
    let short = canonical.rsplit('.').next().unwrap_or(canonical);
    if stem != short {
        return None;
    }
    let (package, root_tag, root_attrs) = match &doc.root {
        Node::Application {
            tag, attributes, ..
        } => (
            canonical[..canonical.len() - short.len()]
                .trim_end_matches('.')
                .to_string(),
            tag.clone(),
            attributes.clone(),
        ),
        _ => return None,
    };
    let mut scripts = Vec::new();
    let mut ids: Vec<(String, String)> = Vec::new();
    collect(&doc.root, true, &mut scripts, &mut ids);
    let mut imports: Vec<String> = Vec::new();
    let mut members: Vec<String> = Vec::new();
    for body in &scripts {
        split_script_text(body, &mut imports, &mut members);
    }
    let import_map: HashMap<String, String> = imports
        .iter()
        .filter(|path| !path.ends_with(".*"))
        .filter_map(|path| {
            path.rsplit('.')
                .next()
                .map(|last| (last.to_string(), path.clone()))
        })
        .collect();
    let base = root_base_qname(&root_tag);
    let interfaces = attr_value(&root_attrs, "implements").map_or_else(Vec::new, |list| {
        list.split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| resolve_interface(name, &package, &import_map))
            .collect()
    });
    // Script member chunks are source text by origin: parse each
    // chunk into member statements so the synthesized class prints
    // from one AST; a chunk that does not parse at script level
    // rides verbatim as a raw-text member (the previous emission).
    let mut class_members: Vec<Stmt> = Vec::new();
    for member in &members {
        if member.trim().is_empty() {
            continue;
        }
        match ash_asc_parser::parser::parse(member) {
            Ok(parsed) if parsed.packages.is_empty() => class_members.extend(parsed.statements),
            _ => class_members.push(Stmt::new(StmtKind::Placeholder(
                member.trim_end().to_string(),
            ))),
        }
    }
    for (id, ty) in &ids {
        class_members.push(Stmt::new(StmtKind::Var(
            VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern(id))
                        .with_type(Some(TypeRef::from_printed_spanless(ty))),
                ],
            )
            .with_attrs(Attrs::from_strs(&["public"])),
        )));
    }
    let class = ClassDef::new(Symbol::intern(&stem), class_members)
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_base(base.as_deref().map(TypeRef::from_printed_spanless));
    let mut items: Vec<PackageItem> = imports
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let package_name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(&package))
    };
    let program = Program::new(vec![Package::new(package_name, items)], Vec::new());
    let out = print_program(
        &program,
        &PrintOptions {
            indent_package_contents: false,
            insert_space_after_type_colon: false,
            ..PrintOptions::default()
        },
    );
    Some(MxmlSuperclass {
        text: out,
        base,
        interfaces,
    })
}
