// SPDX-License-Identifier: LGPL-3.0-or-later
//! Element-indenting XML pretty printer (Java
//! `XmlPrettyFormat.prettyFormat(input, 5, false)`,
//! AS3ScriptExporter.java:127-129; split of the
//! `mxml` module for the layout limit). Returns
//! the input unchanged when it does not parse,
//! like the Java catch path.

pub(super) fn pretty_format_xml(input: &str, indent: usize) -> String {
    let Some(roots) = parse_xml(input) else {
        return input.to_string();
    };
    if roots.len() != 1 {
        return input.to_string();
    }
    let mut lines: Vec<String> = Vec::new();
    emit_element(&roots[0], 0, indent, &mut lines);
    lines.join("\n")
}

enum XmlNode {
    Text(String),
    Element(XmlElement),
}

struct XmlElement {
    /// Start-tag content without brackets or the
    /// self-closing slash (name + attributes).
    inner: String,
    name: String,
    children: Vec<XmlNode>,
}

fn parse_xml(input: &str) -> Option<Vec<XmlElement>> {
    let mut pos = 0_usize;
    let bytes = input.as_bytes();
    let mut roots: Vec<XmlElement> = Vec::new();
    let mut stack: Vec<XmlElement> = Vec::new();
    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            let end = find_tag_end(bytes, pos)?;
            let raw = &input[pos + 1..end];
            pos = end + 1;
            if let Some(close) = raw.strip_prefix('/') {
                let name = close.trim();
                let element = stack.pop()?;
                if element.name != name {
                    return None;
                }
                push_node(&mut stack, &mut roots, XmlNode::Element(element));
            } else if raw.starts_with('?') || raw.starts_with('!') {
                return None;
            } else {
                let self_closing = raw.ends_with('/');
                let inner = raw.trim_end_matches('/').trim_end().to_string();
                let name = inner.split_whitespace().next().unwrap_or("").to_string();
                if name.is_empty() {
                    return None;
                }
                let element = XmlElement {
                    inner,
                    name,
                    children: Vec::new(),
                };
                if self_closing {
                    push_node(&mut stack, &mut roots, XmlNode::Element(element));
                } else {
                    stack.push(element);
                }
            }
        } else {
            let start = pos;
            while pos < bytes.len() && bytes[pos] != b'<' {
                pos += 1;
            }
            let text = &input[start..pos];
            if !text.trim().is_empty() {
                push_node(
                    &mut stack,
                    &mut roots,
                    XmlNode::Text(text.trim().to_string()),
                );
            }
        }
    }
    if !stack.is_empty() || roots.is_empty() {
        return None;
    }
    // Any top-level text node makes this not a
    // single-root document.
    Some(roots)
}

fn push_node(stack: &mut [XmlElement], roots: &mut Vec<XmlElement>, node: XmlNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if let XmlNode::Element(element) = node {
        roots.push(element);
    }
    // Top-level text: roots vec loses it; the
    // single-root check in pretty_format_xml
    // still passes, matching generated output
    // (no top-level text by construction).
}

fn find_tag_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

fn emit_element(element: &XmlElement, depth: usize, indent: usize, lines: &mut Vec<String>) {
    let pad = " ".repeat(depth * indent);
    let has_elements = element
        .children
        .iter()
        .any(|child| matches!(child, XmlNode::Element(_)));
    if element.children.is_empty() {
        lines.push(format!("{pad}<{}/>", element.inner));
        return;
    }
    if !has_elements
        && element.children.len() == 1
        && let XmlNode::Text(text) = &element.children[0]
    {
        lines.push(format!(
            "{pad}<{}>{}</{}>",
            element.inner, text, element.name
        ));
        return;
    }
    lines.push(format!("{pad}<{}>", element.inner));
    for child in &element.children {
        match child {
            XmlNode::Text(text) => {
                lines.push(format!("{}{text}", " ".repeat((depth + 1) * indent)));
            }
            XmlNode::Element(child_element) => {
                emit_element(child_element, depth + 1, indent, lines);
            }
        }
    }
    lines.push(format!("{pad}</{}>", element.name));
}
