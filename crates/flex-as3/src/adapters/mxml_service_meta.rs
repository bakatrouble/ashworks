//! Component classes outside the document tag walk (RPC service
//! nodes, renderer companion roots) for the driver's component model.
//!
//! The DOM parser gives `HTTPService`/`RemoteObject`/`WebService` and their
//! `<mx:operation>`/`<mx:method>` children dedicated node variants, not
//! `Node::Component`, so the generic `component_tags` walk in `mxml_model`
//! never sees them. The generator materializes the same classes through
//! `service_tag` + `rpc_operation_class`; collecting their `ComponentInfo`
//! views here lets `uses_initialized` resolve from
//! `ComponentInfo.ancestors`/`imxmlobject` (Java `ValueInitializer.java:602-607`)
//! instead of guessing from a name.

use std::collections::{HashMap, HashSet};

use flex_mxml::dom::{Document, Node, Tag};
use flex_mxml::r#gen::{
    ComponentInfo, PackageClassCheck, resolve_tag_class, rpc_operation_class, service_tag,
    state_tag,
};

use super::mxml_model::script_imports;
use flex_resolve::SourcePath;
use flex_resolve::resolve::{AbcCache, AbcMemberTables, component_info};

/// Add merged views for every RPC service/operation class in the document.
pub(crate) fn collect_views(
    doc: &Document,
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    views: &mut HashMap<String, ComponentInfo>,
) {
    for class in service_classes(doc) {
        if !views.contains_key(&class)
            && let Some(info) = component_info(tables, cache, &class)
        {
            views.insert(class, info);
        }
    }
}

/// Add merged views for every component class in generated renderer
/// companions (`itemRenderer` inline `<fx:Component>` bodies and
/// named renderer source files). The generator lowers those bodies
/// as separate documents (Java
/// `InterfaceCompiler.createInlineComponentUnit`,
/// InterfaceCompiler.java:1418-1473: a generated source of the same
/// unit, built against the shared `TypeTable`), so *descendant*
/// tags resolve through the same model as the enclosing document —
/// e.g. a state-specific style on an inner `spark.components.Label`
/// (`color.hovered`) must find the Label style view for
/// `DeclarationHandler.invoke`'s `type.getStyle` step
/// (DeclarationHandler.java:115-121), and the renderer root's
/// inherited `[Bindable]` events
/// (`DataBindingFirstPassEvaluator.findEvents` on the generated
/// renderer class, whose base is that root class) resolve likewise.
/// The enclosing document's tag walk never reaches inside an inline
/// body or a named file, so harvest the whole companion subtree
/// here by the generator's own shapes (`inline_document` / the
/// source-path renderer provider), mirroring the `component_tags`
/// predicate.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors collect_views plus the renderer resolution inputs (check, source path)"
)]
pub(crate) fn collect_renderer_views(
    doc: &Document,
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    check: Option<&PackageClassCheck>,
    source_path: Option<&SourcePath>,
    views: &mut HashMap<String, ComponentInfo>,
) {
    let mut tags = Vec::new();
    let mut seen = HashSet::new();
    companion_tags(&doc.root, source_path, &mut seen, &mut tags);
    for tag in tags {
        let Some(class) = resolve_tag_class(&tag, check) else {
            continue;
        };
        if class == "Object" || class == "Array" || views.contains_key(&class) {
            continue;
        }
        if let Some(info) = component_info(tables, cache, &class) {
            views.insert(class, info);
        }
    }
}

/// Every component tag the generator may look up while lowering a
/// renderer companion under `node`: all component elements of each
/// inline `<fx:Component>` body (root included) and of each named
/// `itemRenderer="…"` source document (recursed into, so nested
/// renderers resolve too). Outside a companion subtree only named
/// `itemRenderer` references are followed — the enclosing document's
/// own tags are already harvested by the `component_tags` walk, and
/// collecting them again here would be a no-op dedup anyway.
fn companion_tags(
    node: &Node,
    source_path: Option<&SourcePath>,
    seen: &mut HashSet<String>,
    out: &mut Vec<Tag>,
) {
    fn walk(
        node: &Node,
        in_companion: bool,
        source_path: Option<&SourcePath>,
        seen: &mut HashSet<String>,
        out: &mut Vec<Tag>,
    ) {
        match node {
            // Inline bodies lower as separate documents sharing the
            // host type table (above): harvest their whole subtree.
            Node::InlineComponent { children, .. } => {
                for child in children {
                    walk(child, true, source_path, seen, out);
                }
            }
            Node::State { line, children, .. } => {
                if in_companion {
                    out.push(state_tag(*line));
                }
                for child in children {
                    walk(child, in_companion, source_path, seen, out);
                }
            }
            Node::Component {
                tag,
                attributes,
                children,
            }
            | Node::Application {
                tag,
                attributes,
                children,
            }
            | Node::Anonymous {
                tag,
                attributes,
                children,
            } => {
                // Same predicate as `component_tags`: lowercase
                // elements are initializers, not components.
                if in_companion
                    && (!tag.local.starts_with(|c: char| c.is_ascii_lowercase())
                        || matches!(
                            tag.local.as_str(),
                            "operation" | "method" | "arguments" | "request"
                        ))
                {
                    out.push(tag.clone());
                }
                for attr in attributes.iter().filter(|attr| attr.name == "itemRenderer") {
                    let name = attr.value.trim();
                    if name.is_empty() || !seen.insert(name.to_string()) {
                        continue;
                    }
                    let Some(named) = named_document(source_path, name) else {
                        continue;
                    };
                    walk(&named.root, true, source_path, seen, out);
                }
                for child in children {
                    walk(child, in_companion, source_path, seen, out);
                }
            }
            _ => {
                for child in children_of(node) {
                    walk(child, in_companion, source_path, seen, out);
                }
            }
        }
    }
    walk(node, false, source_path, seen, out);
}

/// Named renderer source document via the source path (the same
/// provider the generator's renderer lowering uses).
fn named_document(source_path: Option<&SourcePath>, name: &str) -> Option<Document> {
    // Probe site: duplicate components read as a miss (the
    // `hasDefinition` catch, `SourcePath.java:207-209`).
    let file = source_path?.find_file(name).ok()??;
    let text = std::fs::read_to_string(file).ok()?;
    flex_mxml::parser::parse(&text).ok()
}

fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::HttpService { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Request { children, .. }
        | Node::Array { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::State { children, .. } => children,
        _ => &[],
    }
}

/// Classes of every RPC service and operation in the document.
pub(crate) fn service_classes(doc: &Document) -> Vec<String> {
    fn walk(node: &Node, out: &mut Vec<String>, service: Option<&str>) {
        match node {
            Node::HttpService { children, line, .. }
            | Node::RemoteObject { children, line, .. }
            | Node::WebService { children, line, .. } => {
                let local = match node {
                    Node::HttpService { .. } => "HTTPService",
                    Node::RemoteObject { .. } => "RemoteObject",
                    _ => "WebService",
                };
                let tag = service_tag(local, *line);
                if let Some(class) = resolve_tag_class(&tag, None) {
                    out.push(class.clone());
                    for child in children {
                        walk(child, out, Some(&class));
                    }
                }
            }
            Node::Operation { children, .. } | Node::Method { children, .. } => {
                if let Some(class) = service.and_then(rpc_operation_class) {
                    out.push(class.to_string());
                }
                for child in children {
                    walk(child, out, service);
                }
            }
            _ => {
                for child in children_of(node) {
                    walk(child, out, service);
                }
            }
        }
    }

    let mut out = Vec::new();
    walk(&doc.root, &mut out, None);
    out
}

/// Add merged views for classes the document tags never name but
/// the watcher walk resolves receivers against: explicit
/// `<fx:Script>` imports (Java's type table resolves them
/// regardless of tag use: an imported class can root a static
/// chain (`Capabilities.version`) or type a script var the watcher
/// walk resolves segments on (`svc:AbstractService`); sibling
/// `.as` classes fold through `component_info`'s source branch),
/// classes a wildcard import (`import pkg.*;`) makes reachable
/// and the document actually names (identifier tokens in the
/// document text — the type table resolves the wildcard package
/// wholesale, but only named classes can be referenced), and
/// playerglobal builtin receiver types (a segment on a
/// `String`-typed receiver resolves against the builtin class
/// view even though no tag/import names it).
pub(crate) fn collect_import_views(
    doc: &Document,
    text: &str,
    symbols: &flex_resolve::SymbolTable,
    source_path: Option<&SourcePath>,
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    views: &mut HashMap<String, ComponentInfo>,
) {
    let imports = script_imports(doc);
    for imp in &imports {
        if !flex_resolve::resolve::is_wildcard_spec(imp)
            && !views.contains_key(imp)
            && let Some(info) = view_for(tables, cache, source_path, imp)
        {
            views.insert(imp.clone(), info);
        }
    }
    let referenced = referenced_idents(text);
    for imp in &imports {
        let Some(package) = imp.strip_suffix(".*").or_else(|| imp.strip_suffix(":*")) else {
            continue;
        };
        for def in symbols.definitions().keys() {
            let dotted = def.dotted().to_string();
            let dotted = dotted.trim_start_matches('.');
            let Some(short) = dotted
                .strip_prefix(&format!("{package}."))
                .filter(|short| !short.contains('.'))
            else {
                continue;
            };
            if !referenced.contains(short) {
                continue;
            }
            let qname = format!("{package}.{short}");
            if !views.contains_key(&qname)
                && let Some(info) = view_for(tables, cache, source_path, &qname)
            {
                views.insert(qname, info);
            }
        }
    }
    for builtin in [
        "String", "Array", "Object", "Number", "Boolean", "XML", "XMLList", "Date", "RegExp",
        "Error",
    ] {
        if !views.contains_key(builtin)
            && let Some(info) = component_info(tables, cache, builtin)
        {
            views.insert(builtin.to_string(), info);
        }
    }
}

/// Transitive member-type views: Java's type table resolves
/// member types on demand (`SourcePath.findFile` /
/// `resolveInheritance`, `CompilerAPI.java:3230-3268`), so a
/// harvested view's property and method-return types harvest
/// their views too — a type reached only transitively (a
/// sibling's wildcard-imported member type, a framework member
/// type never imported by the document) still resolves for
/// deeper watcher segments. Bounded by the distinct reachable
/// types; cycles terminate on the contains check.
pub(crate) fn harvest_member_type_views(
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    source_path: Option<&SourcePath>,
    views: &mut HashMap<String, ComponentInfo>,
) {
    let mut queue: Vec<String> = views.keys().cloned().collect();
    while let Some(qname) = queue.pop() {
        let Some(info) = views.get(&qname) else {
            continue;
        };
        let mut member_types: Vec<String> = info
            .properties
            .values()
            .filter_map(|prop| prop.type_name.clone())
            .collect();
        member_types.extend(info.method_return_types.values().cloned());
        for ty in member_types {
            let ty = ty.replace(':', ".");
            if !views.contains_key(&ty)
                && let Some(member_info) = view_for(tables, cache, source_path, &ty)
            {
                views.insert(ty.clone(), member_info);
                queue.push(ty);
            }
        }
    }
}

/// Merged view for one imported class: the SWC/source census
/// first, then the source-path sibling file directly (sibling
/// units may not be seeded into the census at this document's
/// parse1 yet; Java's type table resolves them through
/// `SourcePath.findFile`, `SourcePath.java:146-163`).
fn view_for(
    tables: &AbcMemberTables<'_>,
    cache: &AbcCache,
    source_path: Option<&SourcePath>,
    qname: &str,
) -> Option<ComponentInfo> {
    // One chained walk: census levels fold as before, unseeded
    // sibling levels fold from their source files and the walk
    // continues through their bases (previously the fallback
    // stopped at the first source level).
    flex_resolve::resolve::component_info_with_sources(tables, cache, source_path, qname)
}

/// Identifier tokens appearing anywhere in the document text
/// (script bodies, attribute values, tag names): the names a
/// wildcard-imported class could be referenced by. Shared with
/// the parse1 census seeding (`seed_source_path_imports`), which
/// expands wildcard imports over exactly these names.
pub(crate) fn referenced_idents(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut cur = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            cur.push(c);
        } else if !cur.is_empty() {
            out.insert(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.insert(cur);
    }
    out
}
