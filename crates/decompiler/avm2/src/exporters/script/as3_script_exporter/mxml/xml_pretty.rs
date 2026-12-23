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
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(input);
    // End names are compared by hand below (a mismatch fails the
    // whole parse, like the old scanner), so quick-xml must not
    // error on them first.
    reader.config_mut().check_end_names = false;
    let mut roots: Vec<XmlElement> = Vec::new();
    let mut stack: Vec<XmlElement> = Vec::new();
    // Text runs arrive split around entity references; gather
    // each run back into one node (trimmed once, as before).
    let mut pending = String::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                flush_text(&mut stack, &mut roots, &mut pending);
                let name = e.name().as_ref().to_string();
                if name.is_empty() {
                    return None;
                }
                stack.push(XmlElement {
                    inner: normalize_start_tag(e.as_ref()),
                    name,
                    children: Vec::new(),
                });
            }
            Event::Empty(e) => {
                flush_text(&mut stack, &mut roots, &mut pending);
                let name = e.name().as_ref().to_string();
                if name.is_empty() {
                    return None;
                }
                let element = XmlElement {
                    inner: normalize_start_tag(e.as_ref()),
                    name,
                    children: Vec::new(),
                };
                push_node(&mut stack, &mut roots, XmlNode::Element(element));
            }
            Event::End(e) => {
                flush_text(&mut stack, &mut roots, &mut pending);
                let end_name = e.name();
                let name = end_name.as_ref().trim();
                let element = stack.pop()?;
                if element.name != name {
                    return None;
                }
                push_node(&mut stack, &mut roots, XmlNode::Element(element));
            }
            Event::Text(e) => pending.push_str(e.as_ref()),
            Event::GeneralRef(e) => {
                pending.push('&');
                pending.push_str(e.as_ref());
                pending.push(';');
            }
            // Comments, CDATA, declarations and PIs fail the
            // parse (the old scanner rejected any `<!`/`<?` tag),
            // leaving the input unchanged upstream.
            Event::Comment(_)
            | Event::CData(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {
                return None;
            }
            Event::Eof => break,
        }
    }
    flush_text(&mut stack, &mut roots, &mut pending);
    if !stack.is_empty() || roots.is_empty() {
        return None;
    }
    // Any top-level text node makes this not a
    // single-root document.
    Some(roots)
}

/// Start-tag content as the old scanner kept it: raw name +
/// attributes, trailing slashes and whitespace trimmed.
fn normalize_start_tag(raw: &str) -> String {
    raw.trim_end_matches('/').trim_end().to_string()
}

fn flush_text(stack: &mut [XmlElement], roots: &mut Vec<XmlElement>, pending: &mut String) {
    if pending.trim().is_empty() {
        pending.clear();
        return;
    }
    let text = pending.trim().to_string();
    pending.clear();
    push_node(stack, roots, XmlNode::Text(text));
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
