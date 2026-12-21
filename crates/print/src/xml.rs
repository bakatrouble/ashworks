//! The XML printer: renders an [`ash_ast::xml::XmlDoc`] (or a
//! single [`ash_ast::xml::XmlNode`]) through the shared
//! [`ash_doc_ir`] document IR, with holes rendered by a
//! caller-supplied callback.
//!
//! Text nodes carry entity-decoded content, so printing
//! re-encodes the characters that are structural or would
//! re-decode differently: `&` always, `{`/`}` always (embeds are
//! separate holes), `<` in text content, and a backslash that
//! begins a `\uXXXX` escape. Attribute values additionally encode
//! their quote character. CDATA, comments, PIs, and declarations
//! are emitted verbatim from their inner text. A computed name
//! prints as `{hole}` in name position; a recovered (mismatched,
//! empty-closed, or unclosed) element prints its close name as
//! written, or `</>` when there is none.

use ash_ast::xml::{XmlAttrValue, XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode};
use ash_doc_ir::Doc;

/// Print one XML document. `is_list` mirrors the E4X literal form:
/// a fragment root prints its `<>…</>` markers from the tree; a
/// non-fragment root with `is_list` set (`<>` wrapped by hand) gets
/// fragment markers around it.
#[must_use]
pub fn print_doc<H>(doc: &XmlDoc<H>, is_list: bool, hole: &dyn Fn(&H) -> Doc) -> Doc {
    if is_list && !matches!(doc.root, XmlNode::Fragment(_)) {
        return Doc::concat([Doc::text("<>"), node_doc(&doc.root, hole), Doc::text("</>")]);
    }
    node_doc(&doc.root, hole)
}

/// Print one XML node, with `hole` rendering each `{…}` payload
/// (without the braces).
#[must_use]
pub fn print_node<H>(node: &XmlNode<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    node_doc(node, hole)
}

fn node_doc<H>(node: &XmlNode<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    match node {
        XmlNode::Element(element) => element_doc(element, hole),
        XmlNode::Fragment(fragment) => fragment_doc(fragment, hole),
        XmlNode::Text { decoded, .. } => Doc::text(encode_text(decoded)),
        XmlNode::CData { text, .. } => Doc::text(format!("<![CDATA[{text}]]>")),
        XmlNode::Comment { text, .. } => Doc::text(format!("<!--{text}-->")),
        XmlNode::Pi { text, .. } => Doc::text(format!("<?{text}?>")),
        XmlNode::Decl { text, .. } => Doc::text(format!("<!{text}>")),
        XmlNode::Raw { text, .. } => Doc::text(text.clone()),
        XmlNode::Hole(payload) => brace_doc(hole(payload)),
    }
}

fn brace_doc(inner: Doc) -> Doc {
    Doc::concat([Doc::text("{"), inner, Doc::text("}")])
}

fn fragment_doc<H>(fragment: &XmlFragment<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    let mut parts = vec![Doc::text("<>")];
    for child in &fragment.children {
        parts.push(node_doc(child, hole));
    }
    parts.push(close_doc(fragment.close_name.as_ref(), hole));
    Doc::concat(parts)
}

fn element_doc<H>(element: &XmlElement<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    let mut parts = vec![Doc::text("<"), name_doc(&element.name, hole)];
    for attr in &element.attrs {
        parts.push(Doc::text(" "));
        parts.push(name_doc(&attr.name, hole));
        if let Some(value) = &attr.value {
            parts.push(Doc::text("="));
            parts.push(attr_value_doc(value, hole));
        }
    }
    if element.self_closing {
        parts.push(Doc::text("/>"));
        return Doc::concat(parts);
    }
    parts.push(Doc::text(">"));
    for child in &element.children {
        parts.push(node_doc(child, hole));
    }
    parts.push(close_doc(element.close_name.as_ref(), hole));
    Doc::concat(parts)
}

fn close_doc<H>(close_name: Option<&XmlName<H>>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    match close_name {
        Some(XmlName::Named(qname)) => Doc::text(format!("</{}>", qname.written())),
        Some(XmlName::Computed(payload)) => {
            Doc::concat([Doc::text("</"), brace_doc(hole(payload)), Doc::text(">")])
        }
        Some(XmlName::Empty) | None => Doc::text("</>"),
    }
}

fn name_doc<H>(name: &XmlName<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    match name {
        XmlName::Named(qname) => Doc::text(qname.written()),
        XmlName::Computed(payload) => brace_doc(hole(payload)),
        XmlName::Empty => Doc::text(String::new()),
    }
}

fn attr_value_doc<H>(value: &XmlAttrValue<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    match value {
        XmlAttrValue::Quoted { decoded, quote } => {
            Doc::text(format!("{quote}{}{quote}", encode_attr(decoded, *quote)))
        }
        XmlAttrValue::Hole(payload) => brace_doc(hole(payload)),
    }
}

/// Encode decoded text content for re-scan.
fn encode_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &ch) in chars.iter().enumerate() {
        if at_unicode_escape(&chars, i) {
            out.push_str("\\u005c");
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            '<' => out.push_str("&lt;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Encode a decoded attribute value (inside `quote`) for re-scan.
fn encode_attr(text: &str, quote: char) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &ch) in chars.iter().enumerate() {
        if at_unicode_escape(&chars, i) {
            out.push_str("\\u005c");
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            '"' if quote == '"' => out.push_str("&quot;"),
            '\'' if quote == '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn at_unicode_escape(chars: &[char], index: usize) -> bool {
    chars.get(index) == Some(&'\\')
        && chars.get(index + 1) == Some(&'u')
        && chars
            .get(index + 2..index + 6)
            .is_some_and(|hex| hex.iter().all(|&c| c.is_ascii_hexdigit()))
}
