//! `fx:Object` direct-child kind rules: value-kind children
//! (`Array`/`XML`/`XMLList`/`Model`/`Vector` routing), duplicate
//! initializers, and illegal language nodes. Split from
//! `mxml_object_checks` for the layout cap; see that module for the
//! routing model.

use std::collections::HashSet;

use flex_mxml::dom::{Attribute, Node};
use flex_mxml::r#gen::ValidationError;

use super::mxml_model::children_of;
use super::mxml_object_checks::{SPECIAL_ATTRS, err};

pub(super) fn node_line(node: &Node) -> u32 {
    match node {
        Node::Component { tag, .. }
        | Node::Anonymous { tag, .. }
        | Node::Application { tag, .. } => tag.line,
        Node::Primitive { line, .. }
        | Node::Binding { line, .. }
        | Node::State { line, .. }
        | Node::Xml { line, .. }
        | Node::Model { line, .. }
        | Node::Vector { line, .. }
        | Node::Script { line, .. }
        | Node::Style { line, .. } => *line,
        _ => 0,
    }
}

/// First element child's line (`Array`/`XMLList` nodes carry no line).
pub(super) fn first_child_line(node: &Node) -> u32 {
    children_of(node)
        .iter()
        .map(node_line)
        .find(|l| *l > 0)
        .unwrap_or(0)
}

pub(super) fn dup_check(
    seen: &mut HashSet<String>,
    name: &str,
    line: u32,
    out: &mut Vec<ValidationError>,
) {
    if !seen.insert(name.to_string()) {
        err(
            out,
            line,
            format!("Multiple initializers for property '{name}'."),
        );
    }
}

/// Direct `Array` child (`SyntaxAnalyzer.java:285-287` over
/// `ArrayNode.attributes`, `ArrayNode.java:37-44`).
pub(super) fn array_child(
    attrs: &[Attribute],
    line: u32,
    lang: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<ValidationError>,
) {
    let mut unknown = false;
    for attr in attrs {
        if !SPECIAL_ATTRS.contains(&attr.name.as_str()) {
            unknown = true;
            err(
                out,
                line,
                format!("Unknown attribute: {} on <{lang}:Array>", attr.name),
            );
        }
    }
    if unknown {
        return;
    }
    if attrs.is_empty() {
        dup_check(seen, "Array", line, out);
    } else {
        err(
            out,
            line,
            "Component declarations are not allowed here.".into(),
        );
    }
}

/// Direct XML/XMLList/Model/Vector child: attribute-free is a dynamic
/// property; any attribute routes unknown (nested declaration).
pub(super) fn value_child(
    kind: &str,
    attrs: &[Attribute],
    line: u32,
    seen: &mut HashSet<String>,
    out: &mut Vec<ValidationError>,
) {
    if attrs.is_empty() {
        dup_check(seen, kind, line, out);
    } else {
        err(
            out,
            line,
            "Component declarations are not allowed here.".into(),
        );
    }
}

/// `(kind name, attributes, line)` for the value-kind direct children.
pub(super) fn value_kind(
    node: &Node,
    parent_line: u32,
) -> Option<(&'static str, &[Attribute], u32)> {
    match node {
        Node::Xml {
            attributes, line, ..
        } => Some(("XML", attributes, *line)),
        Node::XmlList { attributes, .. } => Some((
            "XMLList",
            attributes,
            first_child_line(node).max(parent_line),
        )),
        Node::Model {
            attributes, line, ..
        } => Some(("Model", attributes, *line)),
        Node::Vector {
            attributes, line, ..
        } => Some(("Vector", attributes, *line)),
        _ => None,
    }
}

/// Non-value language nodes outside the legal set
/// (`ComponentBuilder.java:660-672,1038-1048`).
pub(super) fn illegal_language_node(
    node: &Node,
    lang: &str,
    parent_line: u32,
    out: &mut Vec<ValidationError>,
) {
    let local = match node {
        Node::Style { .. } => "Style",
        Node::Metadata { .. } => "Metadata",
        Node::Binding { .. } => "Binding",
        Node::State { .. } => "State",
        Node::DesignLayer { .. } => "DesignLayer",
        Node::Private { .. } => "Private",
        Node::Definition { .. } => "Definition",
        Node::InlineComponent { .. } => "Component",
        Node::HttpService { .. } => "HTTPService",
        Node::RemoteObject { .. } => "RemoteObject",
        Node::WebService { .. } => "WebService",
        Node::Operation { .. } => "operation",
        Node::Method { .. } => "method",
        Node::Arguments { .. } => "arguments",
        Node::Request { .. } => "request",
        _ => return,
    };
    let line = node_line(node);
    err(
        out,
        if line > 0 { line } else { parent_line },
        format!("<{lang}:{local}> is not allowed here."),
    );
}
