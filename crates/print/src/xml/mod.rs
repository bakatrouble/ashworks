//! The XML printer: renders an [`ash_ast::xml::XmlDoc`] (or a
//! single [`ash_ast::xml::XmlNode`]) through the shared
//! [`ash_doc_ir`] document IR, with holes rendered by a
//! caller-supplied callback.
//!
//! The default [`XmlPrintOptions`] are the E4X canonical mode:
//! text nodes carry entity-decoded content, so printing
//! re-encodes the characters that are structural or would
//! re-decode differently: `&` always, `{`/`}` always (embeds are
//! separate holes), `<` in text content, and a backslash that
//! begins a `\uXXXX` escape. Attribute values additionally
//! encode their quote character. CDATA, comments, PIs,
//! declarations, and [`XmlNode::Raw`](ash_ast::xml::XmlNode::Raw)
//! chunks are emitted verbatim from their inner text. A
//! computed name prints as `{hole}` in name position; a
//! recovered (mismatched, empty-closed, or unclosed) element
//! prints its close name as written, or `</>` when there is
//! none.
//!
//! [`XmlPrintOptions::standalone`] switches to plain-XML
//! generation, byte-matching the former genco-xml items:
//! `>` and (in attributes) `<`, tab, newline, and CR are
//! entity-encoded, braces and backslashes stay literal, and
//! fragments print without `<>…</>` markers. The `element` /
//! `empty_element` / `text` / `raw` builders construct
//! generation trees; `element_doc` and friends build documents
//! directly for compositional (token-stream-shaped) callers.

use ash_ast::xml::{XmlAttrValue, XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode};
use ash_doc_ir::Doc;

/// Printing knobs. The [`Default`] is the E4X canonical mode
/// (see the module docs); [`XmlPrintOptions::standalone`] is
/// the plain-XML generation mode.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent escaping knobs distinguishing the E4X and standalone modes"
)]
pub struct XmlPrintOptions {
    /// Force every attribute value's quote character (`None`
    /// keeps each value's stored quote, the parsed spelling).
    pub attribute_quote: Option<char>,
    /// A space before `/>` on self-closing elements.
    pub empty_element_space: bool,
    /// Print `<>…</>` markers around fragments.
    pub fragment_markers: bool,
    /// Wrap hole documents in `{…}` (E4X embeds). Generation
    /// builders turn this off when holes carry document
    /// fragments instead of expressions.
    pub hole_braces: bool,
    /// Encode `{`/`}` in text and attribute values (E4X
    /// re-scan safety: braces would reopen an embed).
    pub escape_braces: bool,
    /// Encode a backslash that begins a `\uXXXX` escape.
    pub escape_unicode_escapes: bool,
    /// Encode `>` as `&gt;` in text and attribute values.
    pub escape_gt: bool,
    /// Encode `<` as `&lt;` in attribute values (text content
    /// always encodes `<`).
    pub escape_attr_markup: bool,
    /// Encode tab/newline/CR in attribute values as
    /// `&#x9;`/`&#xA;`/`&#xD;`.
    pub escape_attr_controls: bool,
    /// Encode CR in text content as `&#xD;`.
    pub escape_text_cr: bool,
}

impl Default for XmlPrintOptions {
    /// The E4X canonical mode.
    fn default() -> Self {
        Self {
            attribute_quote: None,
            empty_element_space: false,
            fragment_markers: true,
            hole_braces: true,
            escape_braces: true,
            escape_unicode_escapes: true,
            escape_gt: false,
            escape_attr_markup: false,
            escape_attr_controls: false,
            escape_text_cr: false,
        }
    }
}

impl XmlPrintOptions {
    /// Plain-XML generation mode, matching the former
    /// genco-xml item escaping byte-for-byte.
    #[must_use]
    pub fn standalone() -> Self {
        Self {
            escape_braces: false,
            escape_unicode_escapes: false,
            escape_gt: true,
            escape_attr_markup: true,
            escape_attr_controls: true,
            escape_text_cr: true,
            fragment_markers: false,
            ..Self::default()
        }
    }

    /// The quote builders stamp on new attribute values: the
    /// forced quote, else double quotes.
    fn builder_quote(&self) -> char {
        self.attribute_quote.unwrap_or('"')
    }
}

/// Print one XML document. `is_list` mirrors the E4X literal form:
/// a fragment root prints its `<>…</>` markers from the tree; a
/// non-fragment root with `is_list` set (`<>` wrapped by hand) gets
/// fragment markers around it.
#[must_use]
pub fn print_doc<H>(doc: &XmlDoc<H>, is_list: bool, hole: &dyn Fn(&H) -> Doc) -> Doc {
    print_doc_with_options(doc, is_list, hole, &XmlPrintOptions::default())
}

/// [`print_doc`] under explicit [`XmlPrintOptions`].
#[must_use]
pub fn print_doc_with_options<H>(
    doc: &XmlDoc<H>,
    is_list: bool,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    if is_list && !matches!(doc.root, XmlNode::Fragment(_)) {
        return Doc::concat([
            Doc::text("<>"),
            node_doc(&doc.root, hole, options),
            Doc::text("</>"),
        ]);
    }
    node_doc(&doc.root, hole, options)
}

/// Print one XML node, with `hole` rendering each `{…}` payload
/// (without the braces).
#[must_use]
pub fn print_node<H>(node: &XmlNode<H>, hole: &dyn Fn(&H) -> Doc) -> Doc {
    print_node_with_options(node, hole, &XmlPrintOptions::default())
}

/// [`print_node`] under explicit [`XmlPrintOptions`].
#[must_use]
pub fn print_node_with_options<H>(
    node: &XmlNode<H>,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    node_doc(node, hole, options)
}

/// Print a node sequence (a document's top-level nodes, or a
/// generated fragment) as one document.
#[must_use]
pub fn print_nodes<H>(
    nodes: &[XmlNode<H>],
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    Doc::concat(
        nodes
            .iter()
            .map(|node| node_doc(node, hole, options))
            .collect::<Vec<_>>(),
    )
}

fn node_doc<H>(node: &XmlNode<H>, hole: &dyn Fn(&H) -> Doc, options: &XmlPrintOptions) -> Doc {
    match node {
        XmlNode::Element(element) => element_node_doc(element, hole, options),
        XmlNode::Fragment(fragment) => fragment_doc(fragment, hole, options),
        XmlNode::Text { decoded, .. } => Doc::text(encode_text(decoded, options)),
        XmlNode::CData { text, .. } => Doc::text(format!("<![CDATA[{text}]]>")),
        XmlNode::Comment { text, .. } => Doc::text(format!("<!--{text}-->")),
        XmlNode::Pi { text, .. } => Doc::text(format!("<?{text}?>")),
        XmlNode::Decl { text, .. } => Doc::text(format!("<!{text}>")),
        XmlNode::Raw { text, .. } => Doc::text(text.clone()),
        XmlNode::Hole(payload) => hole_doc(payload, hole, options),
    }
}

fn hole_doc<H>(payload: &H, hole: &dyn Fn(&H) -> Doc, options: &XmlPrintOptions) -> Doc {
    let inner = hole(payload);
    if options.hole_braces {
        Doc::concat([Doc::text("{"), inner, Doc::text("}")])
    } else {
        inner
    }
}

fn fragment_doc<H>(
    fragment: &XmlFragment<H>,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    let mut parts = Vec::new();
    if options.fragment_markers {
        parts.push(Doc::text("<>"));
    }
    for child in &fragment.children {
        parts.push(node_doc(child, hole, options));
    }
    if options.fragment_markers {
        parts.push(close_doc(fragment.close_name.as_ref(), hole, options));
    }
    Doc::concat(parts)
}

fn element_node_doc<H>(
    element: &XmlElement<H>,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    let mut parts = vec![Doc::text("<"), name_doc(&element.name, hole, options)];
    for attr in &element.attrs {
        parts.push(Doc::text(" "));
        parts.push(name_doc(&attr.name, hole, options));
        if let Some(value) = &attr.value {
            parts.push(Doc::text("="));
            parts.push(attr_value_doc(value, hole, options));
        }
    }
    if element.self_closing {
        parts.push(Doc::text(if options.empty_element_space {
            " />"
        } else {
            "/>"
        }));
        return Doc::concat(parts);
    }
    parts.push(Doc::text(">"));
    for child in &element.children {
        parts.push(node_doc(child, hole, options));
    }
    parts.push(close_doc(element.close_name.as_ref(), hole, options));
    Doc::concat(parts)
}

fn close_doc<H>(
    close_name: Option<&XmlName<H>>,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    match close_name {
        Some(XmlName::Named(qname)) => Doc::text(format!("</{}>", qname.written())),
        Some(XmlName::Computed(payload)) => Doc::concat([
            Doc::text("</"),
            hole_doc(payload, hole, options),
            Doc::text(">"),
        ]),
        Some(XmlName::Empty) | None => Doc::text("</>"),
    }
}

fn name_doc<H>(name: &XmlName<H>, hole: &dyn Fn(&H) -> Doc, options: &XmlPrintOptions) -> Doc {
    match name {
        XmlName::Named(qname) => Doc::text(qname.written()),
        XmlName::Computed(payload) => hole_doc(payload, hole, options),
        XmlName::Empty => Doc::text(String::new()),
    }
}

fn attr_value_doc<H>(
    value: &XmlAttrValue<H>,
    hole: &dyn Fn(&H) -> Doc,
    options: &XmlPrintOptions,
) -> Doc {
    match value {
        XmlAttrValue::Quoted { decoded, quote } => {
            let quote = options.attribute_quote.unwrap_or(*quote);
            Doc::text(format!(
                "{quote}{}{quote}",
                encode_attr(decoded, quote, options)
            ))
        }
        XmlAttrValue::Hole(payload) => hole_doc(payload, hole, options),
    }
}

/// Encode decoded text content for re-scan / standalone emit.
fn encode_text(text: &str, options: &XmlPrintOptions) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &ch) in chars.iter().enumerate() {
        if options.escape_unicode_escapes && at_unicode_escape(&chars, i) {
            out.push_str("\\u005c");
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '{' if options.escape_braces => out.push_str("&#123;"),
            '}' if options.escape_braces => out.push_str("&#125;"),
            '<' => out.push_str("&lt;"),
            '>' if options.escape_gt => out.push_str("&gt;"),
            '\r' if options.escape_text_cr => out.push_str("&#xD;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Encode a decoded attribute value (inside `quote`).
fn encode_attr(text: &str, quote: char, options: &XmlPrintOptions) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &ch) in chars.iter().enumerate() {
        if options.escape_unicode_escapes && at_unicode_escape(&chars, i) {
            out.push_str("\\u005c");
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '{' if options.escape_braces => out.push_str("&#123;"),
            '}' if options.escape_braces => out.push_str("&#125;"),
            '<' if options.escape_attr_markup => out.push_str("&lt;"),
            '>' if options.escape_gt => out.push_str("&gt;"),
            '\t' if options.escape_attr_controls => out.push_str("&#x9;"),
            '\n' if options.escape_attr_controls => out.push_str("&#xA;"),
            '\r' if options.escape_attr_controls => out.push_str("&#xD;"),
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

pub mod build;

pub use build::{
    cdata, element, element_doc, empty_element, empty_element_doc, raw, raw_doc, text, text_doc,
};
