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
/// Rendered through the shared XML printer: attribute values and
/// text are XML-escaped on emit where the manual writer
/// interpolated them raw, so values containing `&`/`<`/`"` now
/// serialize to parseable XML with identical DOM meaning (see
/// mxml-gencode.md). Gates and paired-element form unchanged.
pub(super) fn ser_xml_node(node: &Node) -> Option<String> {
    fn xml_node(node: &Node) -> Option<ash_ast::xml::XmlNode<String>> {
        let options = ash_print::xml::XmlPrintOptions::standalone();
        match node {
            Node::Text(t) => {
                if t.contains('{') {
                    None
                } else {
                    Some(ash_print::xml::text(t))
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
                    attrs.push((a.name.as_str(), a.value.as_str()));
                }
                let mut body = Vec::with_capacity(children.len());
                for child in children {
                    body.push(xml_node(child)?);
                }
                Some(ash_print::xml::element::<String>(
                    &tag.local, &attrs, body, &options,
                ))
            }
            _ => None,
        }
    }
    let node = xml_node(node)?;
    let rendered = ash_print::xml::print_node_with_options(
        &node,
        &|_: &String| ash_doc_ir::Doc::empty(),
        &ash_print::xml::XmlPrintOptions::standalone(),
    )
    .render(&ash_doc_ir::RenderOptions {
        max_width: usize::MAX,
        ..ash_doc_ir::RenderOptions::default()
    });
    Some(rendered)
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
