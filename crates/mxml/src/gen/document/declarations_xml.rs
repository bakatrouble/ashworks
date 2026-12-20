//! XML literal serialization for declaration values (extracted
//! from `declarations.rs` for the 400-line cap); behavior unchanged.

use crate::dom::Node;

/// Serialize `fx:XML` content the way the reference builders do:
/// elements as `<name attr="value">…</name>` (empty elements expand
/// to a start/end pair), text verbatim (CDATA sections arrive as
/// text). `None` for shapes outside the faithful subset: other
/// node kinds, prefixed (namespaced) elements/attributes, or any
/// binding-expression braces.
///
/// Rendered through genco-xml `Element`/`Text` items (
/// genco adoption): attribute values and text are XML-escaped
/// on emit where the manual writer interpolated them raw, so
/// values containing `&`/`<`/`"` now serialize to parseable
/// XML with identical DOM meaning (see
/// mxml-gencode.md). Gates and paired-element form unchanged.
pub(super) fn ser_xml_node(node: &Node) -> Option<String> {
    fn tokens(node: &Node) -> Option<genco_lang_xml::Tokens> {
        match node {
            Node::Text(t) => {
                if t.contains('{') {
                    None
                } else {
                    Some(genco_lang_xml::Text::tokens(t))
                }
            }
            Node::Anonymous {
                tag,
                attributes,
                children,
            } => {
                if !tag.prefix.is_empty() {
                    return None;
                }
                let mut attrs = Vec::with_capacity(attributes.len());
                for a in attributes {
                    if a.name.contains(':') || a.value.contains('{') {
                        return None;
                    }
                    attrs.push(genco_lang_xml::Attribute {
                        name: &a.name,
                        value: &a.value,
                    });
                }
                let mut body = genco_lang_xml::Tokens::new();
                for child in children {
                    body.append(tokens(child)?);
                }
                Some(genco_lang_xml::Element::tokens(&tag.local, &attrs, &body))
            }
            _ => None,
        }
    }
    let tokens = tokens(node)?;
    genco_lang_xml::FormatOptions::default()
        .format(&tokens)
        .ok()
}

/// `ValueInitializer.fixupXMLString`: drop `\r`, escape `\n`, and
/// `\"` for the `createXMLDocument` string literal.
pub(super) fn fixup_xml_string(orig: &str) -> String {
    let mut out = String::with_capacity(orig.len());
    for c in orig.chars() {
        match c {
            '\r' => {}
            '\n' => out.push_str("\\n"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}
