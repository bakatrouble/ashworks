//! MXML formatting via genco-xml lowering (FLEX-74 follow-up 13).
//!
//! Parse gate: `roxmltree::Document::parse` — malformed XML is
//! refused with that diagnostic, never partially formatted.
//! Lowering is structural over the roxmltree DOM:
//!
//! - elements/attributes become genco-xml `Element` items
//!   (qualified names from source `range_qname` slices,
//!   namespace declarations first, then attributes in source
//!   order; values entity-decoded by the parser and re-escaped
//!   by genco-xml, double-quoted);
//! - self-closing form is preserved (`EmptyElement` when the
//!   source slice ends `/>`, paired form otherwise);
//! - comments, processing instructions, CDATA sections, the
//!   prolog/epilog, and whole `<fx:Script>`/`<mx:Script>`
//!   elements are raw fragments (`Node` items over verbatim
//!   source slices) — script content is NEVER reformatted this
//!   slice (the AS formatter would need depth-rebased embeds;
//!   verbatim is the guarantee-preserving rule, cf. block
//!   comments in the AS path);
//! - layout: element-only bodies put each child on its own
//!   indented line; text-only and mixed bodies stay inline
//!   (adjacent, no added whitespace), so text content is never
//!   reflowed. Whitespace-only text between elements is layout
//!   and is normalized away.
//!
//! Adopted-style deltas vs source spelling (classified, not
//! silent): attribute quote normalization to double quotes,
//! entity-spelling normalization (`&#x41;` → `A`), namespace
//! declarations grouped before attributes, `<x />` →
//! `<x/>`. Re-parsing the output is stable (idempotent).

use crate::error::FormatError;
use crate::format::FormatOptions;
use genco_xml::{Attribute, Element, EmptyElement, Node, Text, Tokens};
use roxmltree::{Document, Node as XmlNode};

/// Map prototype options onto genco-xml's options. Quote style
/// and empty-element spacing are pinned: double quotes (the
/// genco default), no space before `/>`.
#[must_use]
pub fn genco_xml_options(opts: &FormatOptions) -> genco_xml::FormatOptions {
    genco_xml::FormatOptions {
        attribute_quote: genco_xml::AttributeQuote::Double,
        empty_element_space: false,
        insert_final_new_line: opts.insert_final_newline,
    }
}

/// Format one MXML document. Fails with the XML parse
/// diagnostic when the input is not well-formed XML.
pub fn format_mxml(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    let doc =
        Document::parse(src).map_err(|e| FormatError::Xml(format!("XML parse refused: {e}")))?;
    let root = doc.root_element();
    let mut tokens = Tokens::new();
    let prolog = src[..root.range().start].trim_end();
    if !prolog.is_empty() {
        tokens.append(raw_node(prolog));
        tokens.push();
    }
    lower_element(&root, src, opts, 0, &mut tokens);
    let epilog = src[root.range().end..].trim();
    if !epilog.is_empty() {
        tokens.push();
        tokens.append(raw_node(epilog));
    }
    genco_xml_options(opts)
        .format_file(&tokens)
        .map_err(|e| FormatError::Unsupported(format!("genco-xml render failed: {e}")))
}

/// Wrap a verbatim source slice as a raw-markup `Node` item.
fn raw_node(raw: &str) -> Node {
    let mut tokens = Tokens::new();
    tokens.append(raw.to_string());
    Node(tokens)
}

fn indent(opts: &FormatOptions, level: usize) -> String {
    if opts.use_spaces {
        " ".repeat(level * opts.tab_size.max(1))
    } else {
        "\t".repeat(level)
    }
}

/// Qualified element name from its source slice (after `<`, up
/// to whitespace, `/`, or `>`): the exact authored spelling.
fn element_qname(slice: &str) -> &str {
    let after = slice.strip_prefix('<').unwrap_or(slice);
    let end = after
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(after.len());
    &after[..end]
}

fn is_script(node: &XmlNode<'_, '_>) -> bool {
    node.is_element() && node.tag_name().name() == "Script"
}

fn lower_element(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
    out: &mut Tokens,
) {
    if is_script(node) {
        out.append(raw_node(&src[node.range()]));
        return;
    }
    let qname = element_qname(&src[node.range()]);
    let mut owned_attrs: Vec<(String, String)> = Vec::new();
    // `namespaces()` yields every in-scope declaration; emit only
    // those declared on this element (parent-diff), never inherited.
    let parent_ns: Vec<(Option<&str>, &str)> = node.parent().map_or_else(Vec::new, |p| {
        p.namespaces().map(|ns| (ns.name(), ns.uri())).collect()
    });
    for ns in node.namespaces() {
        if parent_ns.contains(&(ns.name(), ns.uri())) {
            continue;
        }
        let name = ns
            .name()
            .map_or_else(|| "xmlns".to_string(), |p| format!("xmlns:{p}"));
        owned_attrs.push((name, ns.uri().to_string()));
    }
    for attr in node.attributes() {
        owned_attrs.push((
            src[attr.range_qname()].to_string(),
            attr.value().to_string(),
        ));
    }
    let attrs: Vec<Attribute<'_>> = owned_attrs
        .iter()
        .map(|(name, value)| Attribute { name, value })
        .collect();
    let slice = &src[node.range()];
    let self_closing = slice.trim_end().ends_with("/>");
    if self_closing && !node.has_children() {
        out.append(EmptyElement::new(qname, &attrs));
        return;
    }
    let body = lower_body(node, src, opts, depth);
    out.append(Element::new(qname, &attrs, &body));
}

fn lower_body(node: &XmlNode<'_, '_>, src: &str, opts: &FormatOptions, depth: usize) -> Tokens {
    let children: Vec<XmlNode<'_, '_>> = node.children().collect();
    let has_markup = children
        .iter()
        .any(|c| c.is_element() || c.is_comment() || c.is_pi());
    let has_text = children.iter().any(|c| {
        c.is_text()
            && (!c.text().unwrap_or("").trim().is_empty() || src[c.range()].contains("<![CDATA["))
    });
    let mut body = Tokens::new();
    if has_markup && !has_text {
        // Element-only body: one child per line, close on its own.
        for child in &children {
            if child.is_text() {
                continue; // whitespace-only layout text
            }
            body.push();
            body.append(indent(opts, depth + 1));
            lower_node(child, src, opts, depth + 1, &mut body);
        }
        body.push();
        body.append(indent(opts, depth));
    } else {
        // Text-only or mixed body: inline, values preserved.
        for child in &children {
            lower_node(child, src, opts, depth + 1, &mut body);
        }
    }
    body
}

fn lower_node(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
    out: &mut Tokens,
) {
    if node.is_element() {
        lower_element(node, src, opts, depth, out);
    } else if node.is_text() {
        let slice = &src[node.range()];
        if slice.contains("<![CDATA[") {
            out.append(raw_node(slice));
        } else {
            out.append(Text::new(node.text().unwrap_or("")));
        }
    } else {
        // Comment or processing instruction: verbatim slice.
        out.append(raw_node(&src[node.range()]));
    }
}
