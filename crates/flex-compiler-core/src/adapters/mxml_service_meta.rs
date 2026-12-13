//! Component classes of RPC service nodes for the driver's component model.
//!
//! The DOM parser gives `HTTPService`/`RemoteObject`/`WebService` and their
//! `<mx:operation>`/`<mx:method>` children dedicated node variants, not
//! `Node::Component`, so the generic `component_tags` walk in `mxml_model`
//! never sees them. The generator materializes the same classes through
//! `service_tag` + `rpc_operation_class`; collecting their `ComponentInfo`
//! views here lets `uses_initialized` resolve from
//! `ComponentInfo.ancestors`/`imxmlobject` (Java `ValueInitializer.java:602-607`)
//! instead of guessing from a name.

use std::collections::HashMap;

use flex_mxml::dom::{Document, Node};
use flex_mxml::r#gen::{ComponentInfo, resolve_tag_class, rpc_operation_class, service_tag};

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
            | Node::Request { children }
            | Node::Array { children, .. }
            | Node::Model { children, .. }
            | Node::Xml { children, .. }
            | Node::XmlList { children, .. }
            | Node::Vector { children, .. }
            | Node::Library { children }
            | Node::Definition { children, .. }
            | Node::Private { children }
            | Node::DesignLayer { children, .. }
            | Node::InlineComponent { children, .. }
            | Node::State { children, .. } => children,
            _ => &[],
        }
    }

    let mut out = Vec::new();
    walk(&doc.root, &mut out, None);
    out
}
