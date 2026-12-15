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
};

use crate::SourcePath;
use crate::resolve::{AbcCache, AbcMemberTables, component_info};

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

/// Add merged views for the root classes of generated renderer
/// companions (`itemRenderer` inline `<fx:Component>` bodies and
/// named renderer source files). The generator lowers those bodies
/// as separate documents whose watched class is the renderer root
/// (Java `DataBindingFirstPassEvaluator.findEvents` on the
/// generated renderer class, whose base is that root class), so
/// root-segment `[Bindable]` events — e.g. an inherited getter
/// with a declared positional bindable event — resolve through the same
/// model the enclosing document uses. The enclosing document's
/// tag walk never reaches the inline root or the named file's
/// root, so harvest them here by the generator's own shapes
/// (`inline_document` / the source-path renderer provider).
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
    renderer_root_tags(&doc.root, source_path, &mut seen, &mut tags);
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

/// Root tags of renderer companions under `node`: the first
/// component element of each inline `<fx:Component>` body, and the
/// root element of each named `itemRenderer="…"` source document
/// (recursed into, so nested renderers resolve too).
fn renderer_root_tags(
    node: &Node,
    source_path: Option<&SourcePath>,
    seen: &mut HashSet<String>,
    out: &mut Vec<Tag>,
) {
    match node {
        Node::InlineComponent { children, .. } => {
            let root = children
                .iter()
                .filter(|child| !matches!(child, Node::Text(_)))
                .find_map(|child| match child {
                    Node::Component { tag, .. } => Some(tag.clone()),
                    _ => None,
                });
            if let Some(tag) = root {
                out.push(tag);
            }
        }
        Node::Component { attributes, .. } | Node::Application { attributes, .. } => {
            for attr in attributes.iter().filter(|attr| attr.name == "itemRenderer") {
                let name = attr.value.trim();
                if name.is_empty() || !seen.insert(name.to_string()) {
                    continue;
                }
                let Some(named) = named_document(source_path, name) else {
                    continue;
                };
                if let Some(tag) = document_root_tag(&named) {
                    out.push(tag);
                }
                renderer_root_tags(&named.root, source_path, seen, out);
            }
        }
        _ => {}
    }
    for child in children_of(node) {
        renderer_root_tags(child, source_path, seen, out);
    }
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

/// Root element tag of a parsed document.
fn document_root_tag(doc: &Document) -> Option<Tag> {
    match &doc.root {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => Some(tag.clone()),
        _ => None,
    }
}

fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children }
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
