//! Stable indented text dump for the typed MXML DOM subset.
//!
//! Split from the `dom` root so the node-type definitions stay under
//! the layout line cap; the dump is one flat dispatch over the node
//! kinds in the supported subset.

use super::{Attribute, Node, Tag};

fn dump_escaped_into(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
}

fn dump_attrs_into(out: &mut String, attrs: &[Attribute]) {
    for (i, a) in attrs.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&a.name);
        out.push_str("=\"");
        dump_escaped_into(out, &a.value);
        out.push('"');
    }
}

fn dump_tag_into(out: &mut String, tag: &Tag, attrs: &[Attribute]) {
    out.push_str(&tag.qualified());
    if !tag.namespace.is_empty() {
        out.push_str(" ns=\"");
        dump_escaped_into(out, &tag.namespace);
        out.push('"');
    }
    if !attrs.is_empty() {
        out.push(' ');
        dump_attrs_into(out, attrs);
    }
}

fn dump_leaf_attrs_text(out: &mut String, attrs: &[Attribute], text: &str) {
    if !attrs.is_empty() {
        dump_attrs_into(out, attrs);
        out.push(' ');
    }
    out.push_str("text=\"");
    dump_escaped_into(out, text);
    out.push('"');
}

fn dump_kids(children: &[Node], indent: usize, out: &mut String) {
    for child in children {
        dump_node(child, indent + 1, out);
    }
}

/// `Label(tag attrs)` header plus children, for the tagged component nodes.
fn dump_tagged(out: &mut String, label: &str, tag: &Tag, attributes: &[Attribute]) {
    out.push_str(label);
    out.push('(');
    dump_tag_into(out, tag, attributes);
    out.push_str(")\n");
}

/// `Label(attrs text="…")` one-liner, for the leaf language nodes.
fn dump_leaf(out: &mut String, label: &str, attributes: &[Attribute], text: &str) {
    out.push_str(label);
    out.push('(');
    dump_leaf_attrs_text(out, attributes, text);
    out.push_str(")\n");
}

/// `Label(attrs)` header plus children, for the untagged container nodes.
fn dump_container(out: &mut String, label: &str, attributes: &[Attribute]) {
    out.push_str(label);
    out.push('(');
    dump_attrs_into(out, attributes);
    out.push_str(")\n");
}

/// Flat dispatch over the DOM node kinds (one arm per variant,
/// mirroring the Java `MxmlNode` subclasses); kept as one function so
/// the 1:1 mapping stays obvious.
#[expect(clippy::too_many_lines, reason = "flat dispatch over DOM node kinds")]
pub(crate) fn dump_node(node: &Node, indent: usize, out: &mut String) {
    for _ in 0..indent {
        out.push_str("  ");
    }
    match node {
        Node::Application {
            tag,
            attributes,
            children,
        } => {
            dump_tagged(out, "Application", tag, attributes);
            dump_kids(children, indent, out);
        }
        Node::Component {
            tag,
            attributes,
            children,
        } => {
            dump_tagged(out, "Component", tag, attributes);
            dump_kids(children, indent, out);
        }
        Node::Anonymous {
            tag,
            attributes,
            children,
        } => {
            dump_tagged(out, "Anonymous", tag, attributes);
            dump_kids(children, indent, out);
        }
        Node::Script {
            attributes, text, ..
        } => dump_leaf(out, "Script", attributes, text),
        Node::Style {
            attributes, text, ..
        } => dump_leaf(out, "Style", attributes, text),
        Node::Metadata {
            attributes, text, ..
        } => dump_leaf(out, "Metadata", attributes, text),
        Node::Declarations { children, .. } => {
            out.push_str("Declarations\n");
            dump_kids(children, indent, out);
        }
        Node::State {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "State", attributes);
            dump_kids(children, indent, out);
        }
        Node::Array {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "Array", attributes);
            dump_kids(children, indent, out);
        }
        Node::Primitive {
            kind,
            attributes,
            text,
            ..
        } => {
            out.push_str(kind.as_str());
            out.push('(');
            dump_leaf_attrs_text(out, attributes, text);
            out.push_str(")\n");
        }
        Node::Binding { attributes, .. } => {
            dump_container(out, "Binding", attributes);
        }
        Node::HttpService {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "HttpService", attributes);
            dump_kids(children, indent, out);
        }
        Node::RemoteObject {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "RemoteObject", attributes);
            dump_kids(children, indent, out);
        }
        Node::WebService {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "WebService", attributes);
            dump_kids(children, indent, out);
        }
        Node::Operation {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "Operation", attributes);
            dump_kids(children, indent, out);
        }
        Node::Method {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "Method", attributes);
            dump_kids(children, indent, out);
        }
        Node::Arguments {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "Arguments", attributes);
            dump_kids(children, indent, out);
        }
        Node::Model {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "Model", attributes);
            dump_kids(children, indent, out);
        }
        Node::Xml {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "Xml", attributes);
            dump_kids(children, indent, out);
        }
        Node::XmlList {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "XmlList", attributes);
            dump_kids(children, indent, out);
        }
        Node::Vector {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "Vector", attributes);
            dump_kids(children, indent, out);
        }
        Node::Library { children, .. } => {
            out.push_str("Library\n");
            dump_kids(children, indent, out);
        }
        Node::Definition {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "Definition", attributes);
            dump_kids(children, indent, out);
        }
        Node::Private { children, .. } => {
            out.push_str("Private\n");
            dump_kids(children, indent, out);
        }
        Node::DesignLayer {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "DesignLayer", attributes);
            dump_kids(children, indent, out);
        }
        Node::Reparent {
            attributes,
            children,
            line: _,
        } => {
            dump_container(out, "Reparent", attributes);
            dump_kids(children, indent, out);
        }
        Node::InlineComponent {
            attributes,
            children,
            ..
        } => {
            dump_container(out, "InlineComponent", attributes);
            dump_kids(children, indent, out);
        }
        Node::Request { children, .. } => {
            out.push_str("Request\n");
            dump_kids(children, indent, out);
        }
        Node::Text(t) => {
            out.push_str("Text(\"");
            dump_escaped_into(out, t);
            out.push_str("\")\n");
        }
    }
}
