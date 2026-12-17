//! Default-property child contiguity (`ComponentBuilder.NonContiguous`).
//!
//! Java: `flex2.compiler.mxml.lang.ChildNodeHandler`'s `INPUT_DP_CHILD` /
//! `INPUT_NON_DP_CHILD` state machine. Once a default-property initializer
//! has been seen, a sibling that initializes something else (a named
//! property, a language node, …) ends the default-property run; a later
//! default initializer is non-contiguous and logs
//! `Child elements of '{parent}' serving as the default property value for
//! '{property}' must be contiguous.` at that child.

use super::manifest::is_named_property_tag;
use super::model::{ComponentInfo, ValidationError};
use crate::dom::{Document, Node, Tag};

/// Contiguity errors for every element of the document whose class view is
/// known (`info` resolves a tag to its class + merged info, the same lookup
/// the builder uses).
#[must_use]
pub fn document_contiguity<F>(doc: &Document, info: &F) -> Vec<ValidationError>
where
    F: Fn(&Tag) -> Option<(String, ComponentInfo)>,
{
    let mut out = Vec::new();
    walk(&doc.root, info, &mut out);
    out
}

fn walk<F>(node: &Node, info: &F, out: &mut Vec<ValidationError>)
where
    F: Fn(&Tag) -> Option<(String, ComponentInfo)>,
{
    if let Node::Application { tag, children, .. }
    | Node::Component { tag, children, .. }
    | Node::Anonymous { tag, children, .. } = node
    {
        if let Some((class, view)) = info(tag) {
            out.extend(contiguity_errors(
                &class,
                view.default_property.as_deref(),
                children,
            ));
        }
        for child in children {
            walk(child, info, out);
        }
        return;
    }
    for child in node_children(node) {
        walk(child, info, out);
    }
}

fn node_children(node: &Node) -> &[Node] {
    match node {
        Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children, .. }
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
        | Node::InlineComponent { children, .. } => children,
        _ => &[],
    }
}

/// Contiguity errors for one element's children.
#[must_use]
pub(crate) fn contiguity_errors(
    class: &str,
    default_property: Option<&str>,
    children: &[Node],
) -> Vec<ValidationError> {
    let Some(property) = default_property else {
        return Vec::new();
    };
    let parent = class.rsplit('.').next().unwrap_or(class);
    let mut out = Vec::new();
    let mut seen_default = false;
    let mut gap = false;
    for child in children {
        if is_default_child(child) {
            if gap && let Some(line) = child_line(child) {
                out.push(ValidationError {
                    line,
                    message: format!(
                        "Child elements of '{parent}' serving as the default property value for '{property}' must be contiguous."
                    ),
                });
            }
            seen_default = true;
        } else if seen_default {
            gap = true;
        }
    }
    out
}

/// A child that initializes the default property (a value node or
/// non-whitespace text).
fn is_default_child(node: &Node) -> bool {
    match node {
        Node::Component { tag, .. } => !is_named_property_tag(tag),
        Node::Anonymous { .. }
        | Node::Array { .. }
        | Node::Primitive { .. }
        | Node::Vector { .. } => true,
        Node::Text(text) => !text.trim().is_empty(),
        _ => false,
    }
}

fn child_line(node: &Node) -> Option<u32> {
    match node {
        Node::Component { tag, .. } | Node::Anonymous { tag, .. } => Some(tag.line),
        Node::Vector { line, .. } => Some(*line),
        _ => None,
    }
}
