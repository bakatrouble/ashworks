//! `.mxml` extraction over the `flex-mxml` DOM.
//!
//! The reference compiles the component to a generated AS3 class in
//! the default package (`fullname='Comp'`, `namespace=''`) whose base
//! is the root element's class, then documents the `<fx:Script>`
//! members and one field per `id` (probed against SDK 4.16.1
//! `toplevel.xml`). This mirrors that shape with the subset parser:
//! script bodies parse via `asc-frontend`'s `parse_script_body`
//! (the entry written for exactly this), and the base class resolves
//! through `flex-mxml`'s tag-class resolution.

use std::path::Path;

use asc_frontend::ast::{Program, StmtKind};
use asc_frontend::parser::parse_script_body_all;
use flex_mxml::dom::{Attribute, Node, Tag};

use crate::asdoc::extract_as;
use crate::asdoc::model::{
    Access, DocComment, Document, Member, MemberKind, Metadata, PackageDef, TypeDef, TypeKind,
};

/// Extract one `.mxml` source plus its compile surface (the
/// `<fx:Script>` contents analyzed as the generated component
/// class). `Err` carries one formatted diagnostic block per
/// parse error (`flex_mxml::parse_all` mirrors the reference
/// collecting sibling errors).
pub fn extract_mxml(
    src: &str,
    source_file: &str,
) -> Result<(Document, crate::asdoc::surface::Surface), Vec<String>> {
    let document = flex_mxml::parse_all(src).map_err(|errors| {
        errors
            .iter()
            .map(|error| mxml_block(src, source_file, error))
            .collect::<Vec<String>>()
    })?;
    let Some(tag) = root_tag(&document.root) else {
        return Err(vec![format!("{source_file}: no root component element")]);
    };
    let name = Path::new(source_file).file_stem().map_or_else(
        || tag.local.clone(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let mut members = vec![Member {
        name: name.clone(),
        kind: MemberKind::Constructor,
        access: Access::Public,
        is_static: false,
        is_final: false,
        is_override: false,
        is_const: false,
        ty: None,
        params: Vec::new(),
        default: None,
        metadata: Vec::new(),
        doc: DocComment::default(),
    }];
    let mut scripts = Vec::new();
    collect_scripts(&document.root, &mut scripts);
    let mut ids = Vec::new();
    collect_ids(&document.root, &mut ids);
    let programs = parse_scripts(src, source_file, &scripts)?;
    for (text, program, _) in &programs {
        members.extend(script_program_members(text, program));
    }
    let surface = script_surface(&programs, &ids, &name);
    for (id, ty) in ids {
        if members.iter().any(|m| m.name == id) {
            continue;
        }
        members.push(Member {
            name: id,
            kind: MemberKind::Field,
            access: Access::Public,
            is_static: false,
            is_final: false,
            is_override: false,
            is_const: false,
            ty: Some(ty),
            params: Vec::new(),
            default: None,
            // Generated component-class fields are `[Bindable]`.
            metadata: vec![Metadata {
                name: "Bindable".to_string(),
                args: Vec::new(),
            }],
            doc: DocComment::default(),
        });
    }
    let mut pkg = PackageDef::default();
    pkg.types.push(TypeDef {
        name,
        kind: TypeKind::Class,
        package: String::new(),
        access: Access::Public,
        is_final: false,
        is_dynamic: false,
        base: Some(class_of(&tag)),
        interfaces: Vec::new(),
        bases: Vec::new(),
        imports: Vec::new(),
        source_file: source_file.to_string(),
        metadata: Vec::new(),
        doc: DocComment::default(),
        members,
    });
    Ok((
        Document {
            packages: vec![pkg],
        },
        surface,
    ))
}

/// One `flex-mxml` parse error as a `ConsoleLogger` block when the
/// variant carries a line/column (the reference locator shape).
fn mxml_block(src: &str, path: &str, error: &flex_mxml::ParseError) -> String {
    use flex_mxml::ParseError;
    let body = error.to_string();
    match error {
        ParseError::EmptyDocument { line, col }
        | ParseError::MismatchedEnd { line, col, .. }
        | ParseError::InvalidToken { line, col, .. }
        | ParseError::UnexpectedElementAt { line, col, .. }
        | ParseError::TrailingContent { line, col, .. }
        | ParseError::TrailingText { line, col, .. }
        | ParseError::WhitespaceBeforePi { line, col }
        | ParseError::ConflictingLanguageNamespace { line, col, .. }
        | ParseError::InlineSecondRoot { line, col, .. } => {
            crate::asdoc::diag::error_block_at(path, src, *line, *col, &body)
        }
        ParseError::ScannerError {
            line,
            col,
            colon: true,
            ..
        } => crate::asdoc::diag::error_block_colon_at(path, src, *line, *col, &body),
        ParseError::ScannerError {
            line,
            col,
            colon: false,
            ..
        } => crate::asdoc::diag::error_block_at(path, src, *line, *col, &body),
        _ => format!("{path}: {body}"),
    }
}

/// Parse every script body once (all syntax errors, mapped to
/// file lines like the reference's generated-code diagnostics).
/// Each entry is `(text, program, base byte offset in the file)`.
fn parse_scripts(
    src: &str,
    source_file: &str,
    scripts: &[(String, u32)],
) -> Result<Vec<(String, Program, usize)>, Vec<String>> {
    let mut programs = Vec::new();
    for (text, line) in scripts {
        let base = script_base_offset(src, text, *line);
        let program = parse_script_body_all(text).map_err(|errors| {
            errors
                .iter()
                .map(|error| {
                    crate::asdoc::diag::error_block_mxml(
                        source_file,
                        src,
                        base.saturating_add(error.offset),
                        &error.message,
                    )
                })
                .collect::<Vec<String>>()
        })?;
        programs.push((text.clone(), program, base));
    }
    Ok(programs)
}

/// Generated-class scope (script members plus `id` fields) and
/// the merged, file-shifted compile surface of all scripts.
fn script_surface(
    programs: &[(String, Program, usize)],
    ids: &[(String, String)],
    owner: &str,
) -> crate::asdoc::surface::Surface {
    let mut class_info = crate::asdoc::surface::ClassInfo {
        owner: owner.to_string(),
        ..crate::asdoc::surface::ClassInfo::default()
    };
    for (_, program, _) in programs {
        for stmt in &program.statements {
            match &stmt.kind {
                StmtKind::Function(fun) => {
                    if let Some(fun_name) = &fun.name {
                        class_info.members.insert(fun_name.to_string());
                        if let Some(ret) = &fun.sig.return_type {
                            class_info
                                .method_returns
                                .insert(fun_name.to_string(), ret.qualified());
                        }
                        let ret_callable = fun.sig.return_type.as_ref().is_none_or(|ret| {
                            crate::asdoc::surface::is_callable_type_token(&ret.qualified())
                        });
                        if fun.is_setter || (fun.is_getter && !ret_callable) {
                            class_info.noncallable.insert(fun_name.to_string());
                        }
                    }
                }
                StmtKind::Var(var) => {
                    for binding in &var.bindings {
                        class_info.members.insert(binding.name.to_string());
                        if let Some(ty) = &binding.ty {
                            class_info
                                .member_types
                                .insert(binding.name.to_string(), ty.qualified());
                            if !crate::asdoc::surface::is_callable_type_token(&ty.qualified()) {
                                class_info.noncallable.insert(binding.name.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for (id, ty) in ids {
        class_info.members.insert(id.clone());
        class_info.member_types.insert(id.clone(), ty.clone());
    }
    let mut surface = crate::asdoc::surface::Surface::default();
    for (text, program, base) in programs {
        let mut part = crate::asdoc::walk::analyze_script_surface(text, program, &class_info);
        part.shift(*base);
        surface.refs.extend(part.refs);
        surface.warnings.extend(part.warnings);
        surface.neg_uint.extend(part.neg_uint);
        surface.member_decls.extend(part.member_decls);
    }
    surface
}

fn script_program_members(script: &str, program: &Program) -> Vec<Member> {
    let comments = crate::asdoc::comment::scan_doc_comments(script);
    let mut members = Vec::new();
    for stmt in &program.statements {
        match &stmt.kind {
            StmtKind::Function(fun) => {
                if let Some(member) = extract_as::function_member(script, &comments, fun, None) {
                    members.push(member);
                }
            }
            StmtKind::Var(var) => {
                members.extend(extract_as::var_members(script, &comments, var));
            }
            _ => {}
        }
    }
    members
}

/// Byte offset in `src` where this script's text begins: the
/// verbatim CDATA/text content searched from the `<fx:Script>`
/// tag line, falling back to its first non-empty line.
fn script_base_offset(src: &str, text: &str, from_line: u32) -> usize {
    let start = line_start_offset(src, from_line);
    if let Some(pos) = src[start..].find(text) {
        return start + pos;
    }
    if let Some(first) = text.lines().find(|line| !line.trim().is_empty())
        && let Some(pos) = src[start..].find(first.trim())
    {
        let in_text = text.find(first).unwrap_or(0) + (first.len() - first.trim_start().len());
        return (start + pos).saturating_sub(in_text);
    }
    start
}

fn line_start_offset(src: &str, line: u32) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut seen = 0;
    for (index, byte) in src.bytes().enumerate() {
        if byte == b'\n' {
            seen += 1;
            if seen == line - 1 {
                return index + 1;
            }
        }
    }
    src.len()
}

/// Resolved class name for a tag (`spark.components.Group`), falling
/// back to the qualified tag text when resolution has no answer.
fn class_of(tag: &Tag) -> String {
    flex_mxml::resolve_tag_class(tag, None).unwrap_or_else(|| {
        if tag.prefix.is_empty() {
            tag.local.clone()
        } else {
            tag.qualified()
        }
    })
}

fn root_tag(node: &Node) -> Option<Tag> {
    match node {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => Some(tag.clone()),
        _ => None,
    }
}

fn attributes(node: &Node) -> &[Attribute] {
    match node {
        Node::Application { attributes, .. }
        | Node::Component { attributes, .. }
        | Node::Anonymous { attributes, .. }
        | Node::Script { attributes, .. }
        | Node::Style { attributes, .. }
        | Node::Metadata { attributes, .. }
        | Node::State { attributes, .. }
        | Node::Array { attributes, .. }
        | Node::Primitive { attributes, .. }
        | Node::Binding { attributes, .. }
        | Node::HttpService { attributes, .. }
        | Node::RemoteObject { attributes, .. }
        | Node::WebService { attributes, .. }
        | Node::Operation { attributes, .. }
        | Node::Method { attributes, .. }
        | Node::Arguments { attributes, .. }
        | Node::Model { attributes, .. }
        | Node::Xml { attributes, .. }
        | Node::XmlList { attributes, .. }
        | Node::Vector { attributes, .. }
        | Node::Definition { attributes, .. }
        | Node::Private { attributes, .. }
        | Node::DesignLayer { attributes, .. }
        | Node::Reparent { attributes, .. }
        | Node::InlineComponent { attributes, .. }
        | Node::Request { attributes, .. } => attributes,
        Node::Declarations { .. } | Node::Library { .. } | Node::Text(_) => &[],
    }
}

fn children(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::Array { children, .. }
        | Node::HttpService { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::Request { children, .. } => children,
        Node::Script { .. }
        | Node::Style { .. }
        | Node::Metadata { .. }
        | Node::State { .. }
        | Node::Primitive { .. }
        | Node::Binding { .. }
        | Node::Text(_) => &[],
    }
}

fn collect_scripts(node: &Node, out: &mut Vec<(String, u32)>) {
    if let Node::Script { text, line, .. } = node {
        out.push((text.clone(), *line));
    }
    for child in children(node) {
        collect_scripts(child, out);
    }
}

fn collect_ids(node: &Node, out: &mut Vec<(String, String)>) {
    if let Node::Application { tag, .. } | Node::Component { tag, .. } | Node::Anonymous { tag, .. } =
        node
        && let Some(attr) = attributes(node).iter().find(|a| a.name == "id")
        && !attr.value.is_empty()
    {
        out.push((attr.value.clone(), class_of(tag)));
    }
    for child in children(node) {
        collect_ids(child, out);
    }
}
