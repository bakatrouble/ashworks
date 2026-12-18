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
//! - comments, processing instructions, CDATA sections, and
//!   the prolog/epilog are raw fragments (`Node` items over
//!   verbatim source slices);
//! - `<mx|fx:Script>`/`<mx|fx:Metadata>` content is formatted
//!   as AS under the FU17 gates (`format_script_element`):
//!   single text/CDATA segment, no gaps/entities/attributes,
//!   element-only parent body. Gated-out elements stay
//!   verbatim slices (Script) or normal lowering (Metadata);
//! - FU17 re-emission decision: open/close tag *bytes* are
//!   preserved verbatim (Royale rebuilds the element and
//!   drops anything its regexes miss); only the content
//!   region between them is re-emitted, Royale-shaped
//!   (Script always CDATA-wrapped, Metadata iff authored;
//!   content re-based at element indent + 1/2 units). Bytes
//!   outside the content region are untouched.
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

use crate::asformat::error::FormatError;
use crate::asformat::format::FormatOptions;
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

/// Format member-shaped Script content via the FU11 class
/// wrap (`package { public class C { … } }`): the port
/// parser refuses bare members at top level, Royale's
/// token formatter tolerates them. Unwrap strips the two
/// added indent levels; any shape surprise ⇒ `None`
/// (verbatim). Returns the body without a trailing newline.
fn format_as_content(content: &str, opts: &FormatOptions) -> Option<String> {
    let wrapped = format!("package p {{\npublic class C {{\n{content}\n}}\n}}");
    let formatted = crate::asformat::format::format_source(&wrapped, opts).ok()?;
    let mut lines: Vec<&str> = formatted.lines().collect();
    if lines.len() < 4 || lines.pop()? != "}" || lines.pop()?.trim() != "}" {
        return None;
    }
    lines.drain(..2);
    let member_indent = indent(opts, 2);
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    for line in lines {
        if line.is_empty() {
            out.push(String::new());
        } else {
            out.push(line.strip_prefix(&member_indent)?.to_string());
        }
    }
    // Edge blank lines are framing, not content (the
    // re-emission adds its own line breaks around the body).
    while out.first().is_some_and(String::is_empty) {
        out.remove(0);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    Some(out.join("\n"))
}

fn is_metadata(node: &XmlNode<'_, '_>) -> bool {
    node.is_element() && node.tag_name().name() == "Metadata"
}

/// True when the parent body lowers element-only (the path
/// that put this element at `depth` indent), so the FU17
/// content base matches the emitted indent. Root = true.
fn parent_element_only(node: &XmlNode<'_, '_>) -> bool {
    let Some(parent) = node.parent() else {
        return true;
    };
    let mut has_markup = false;
    for child in parent.children() {
        if child.is_element() || child.is_comment() || child.is_pi() {
            has_markup = true;
        } else if child.is_text() && !child.text().unwrap_or("").trim().is_empty() {
            return false;
        }
    }
    has_markup
}

/// FU17: format one Script/Metadata element's AS content,
/// returning the rebuilt element slice, or `None` to keep
/// the verbatim/normal treatment. Gates mirror Royale's
/// `MXMLTokenFormatter` (attribute-less `<mx|fx:…>` tags,
/// problems ⇒ original text) plus byte-safety gates Royale
/// does not need (it rebuilds; the port re-emits): single
/// text/CDATA child (no FU13 gaps, no mixed segments), no
/// entity references in plain text, no `]]>` in output,
/// no `<`/`&` in output emitted as plain text.
fn format_script_element(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
) -> Option<String> {
    let slice = &src[node.range()];
    let qname = element_qname(slice);
    let script_tag = match qname {
        "mx:Script" | "fx:Script" => true,
        "mx:Metadata" | "fx:Metadata" => false,
        _ => return None,
    };
    let open_end = slice.find('>')? + 1;
    if slice[..open_end] != format!("<{qname}>") {
        return None; // attributes (or odd spelling): verbatim
    }
    if !parent_element_only(node) {
        return None;
    }
    if !node.children().all(|c| c.is_text()) {
        return None; // FU13 gaps (comment/PI/element): verbatim
    }
    // Interior analysis on authored bytes (roxmltree merges
    // adjacent text/CDATA into one node with a partial
    // range, so child ranges cannot delimit the content).
    let close_start = slice.rfind("</")?;
    let interior = &slice[open_end..close_start];
    let (content, authored_cdata) = match interior
        .trim()
        .strip_prefix("<![CDATA[")
        .and_then(|t| t.strip_suffix("]]>"))
    {
        Some(inner) if !inner.contains("]]>") => (inner, true),
        _ if interior.contains('<') => return None, // mixed segments
        _ => (interior, false),
    };
    if content.contains('\r') || content.trim().is_empty() {
        return None;
    }
    if !authored_cdata && content.contains('&') {
        return None; // entity spellings would be lost
    }
    let body = format_as_content(content, opts)?;
    if body.is_empty() || body.contains("]]>") {
        return None;
    }
    // Royale: Script output is always CDATA; Metadata only
    // when authored as CDATA. Plain-text emission must not
    // introduce markup-significant bytes.
    let emit_cdata = script_tag || authored_cdata;
    if !emit_cdata && (body.contains('<') || body.contains('&')) {
        return None;
    }
    let unit = indent(opts, 1);
    let base = indent(opts, depth);
    // FU18 `mxml-indent-cdata` (Royale default true):
    // markers one unit past the tag, content one past the
    // markers; false puts markers at tag level, content
    // one past that. Plain emission: content one past tag.
    let (marker_indent, content_indent) = if emit_cdata && opts.mxml_indent_cdata {
        (format!("{base}{unit}"), format!("{base}{unit}{unit}"))
    } else if emit_cdata {
        (base.clone(), format!("{base}{unit}"))
    } else {
        (String::new(), format!("{base}{unit}"))
    };
    let lines: Vec<String> = body
        .lines()
        .map(|line| format!("{content_indent}{line}"))
        .collect();
    let close_tag = &slice[close_start..];
    let mut out = String::new();
    out.push_str(&slice[..open_end]);
    out.push('\n');
    if emit_cdata {
        out.push_str(&marker_indent);
        out.push_str("<![CDATA[\n");
    }
    out.push_str(&lines.join("\n"));
    out.push('\n');
    if emit_cdata {
        out.push_str(&marker_indent);
        out.push_str("]]>\n");
    }
    out.push_str(&base);
    out.push_str(close_tag);
    Some(out)
}

fn lower_element(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
    out: &mut Tokens,
) {
    if is_script(node) {
        match format_script_element(node, src, opts, depth) {
            Some(rebuilt) => out.append(raw_node(&rebuilt)),
            None => out.append(raw_node(&src[node.range()])),
        }
        return;
    }
    // Metadata gated out falls through to normal lowering.
    if is_metadata(node)
        && let Some(rebuilt) = format_script_element(node, src, opts, depth)
    {
        out.append(raw_node(&rebuilt));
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
