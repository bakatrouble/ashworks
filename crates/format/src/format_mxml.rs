//! MXML formatting via tree lowering onto the shared XML printer.
//!
//! Parse gate: `roxmltree::Document::parse` — malformed XML is
//! refused with that diagnostic, never partially formatted.
//! Lowering is structural over the roxmltree DOM:
//!
//! - elements/attributes become printer elements
//!   (qualified names from source `range_qname` slices,
//!   namespace declarations first, then attributes in source
//!   order; values entity-decoded by the parser and re-escaped
//!   by the printer, double-quoted);
//! - self-closing form is preserved (printer empty element
//!   when the source slice ends `/>`, paired form otherwise);
//! - comments, processing instructions, CDATA sections, and
//!   the prolog/epilog are verbatim `Raw` nodes over source
//!   slices;
//! - `<mx|fx:Script>`/`<mx|fx:Metadata>` content is formatted
//!   as AS under the gates (`format_script_element`):
//!   single text/CDATA segment, no gaps/entities/attributes,
//!   element-only parent body. Gated-out elements stay
//!   verbatim slices (Script) or normal lowering (Metadata);
//! - re-emission decision: open/close tag *bytes* are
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

use crate::format::FormatOptions;
use ash_ast::xml::XmlNode as TreeNode;
use ash_lint::error::FormatError;
use ash_print::xml::{XmlPrintOptions, element, empty_element, print_nodes, raw, text};
use roxmltree::{Document, Node as XmlNode};

/// Printer options pinned by the MXML formatter: standalone
/// escaping, double-quoted attributes (the builder default),
/// no space before `/>`.
fn tree_options() -> XmlPrintOptions {
    XmlPrintOptions::standalone()
}

/// Format one MXML document. Fails with the XML parse
/// diagnostic when the input is not well-formed XML.
pub fn format_mxml(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    let doc =
        Document::parse(src).map_err(|e| FormatError::Xml(format!("XML parse refused: {e}")))?;
    let root = doc.root_element();
    let mut nodes: Vec<TreeNode<String>> = Vec::new();
    let prolog = src[..root.range().start].trim_end();
    if !prolog.is_empty() {
        nodes.push(raw_node(prolog));
        nodes.push(text("\n"));
    }
    nodes.push(lower_element(&root, src, opts, 0));
    let epilog = src[root.range().end..].trim();
    if !epilog.is_empty() {
        nodes.push(text("\n"));
        nodes.push(raw_node(epilog));
    }
    let options = tree_options();
    let mut out = print_nodes(&nodes, &hole, &options).render(&ash_doc_ir::RenderOptions {
        max_width: usize::MAX,
        ..ash_doc_ir::RenderOptions::default()
    });
    if opts.insert_final_newline && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

fn hole(_: &String) -> ash_doc_ir::Doc {
    ash_doc_ir::Doc::empty()
}

/// Wrap a verbatim source slice as a raw-markup tree node.
fn raw_node(raw_text: &str) -> TreeNode<String> {
    raw(raw_text)
}

fn attr_refs(attrs: &[(String, String)]) -> Vec<(&str, &str)> {
    attrs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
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

/// Format member-shaped Script content via the class
/// wrap (`package { public class C { … } }`): the port
/// parser refuses bare members at top level, Royale's
/// token formatter tolerates them. Unwrap strips the two
/// added indent levels; any shape surprise ⇒ `None`
/// (verbatim). Returns the body without a trailing newline.
fn format_as_content(content: &str, opts: &FormatOptions) -> Option<String> {
    let wrapped = format!("package p {{\npublic class C {{\n{content}\n}}\n}}");
    let formatted = crate::format::format_source(&wrapped, opts).ok()?;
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
/// that put this element at `depth` indent), so the /// content base matches the emitted indent. Root = true.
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

///: format one Script/Metadata element's AS content,
/// returning the rebuilt element slice, or `None` to keep
/// the verbatim/normal treatment. Gates mirror Royale's
/// `MXMLTokenFormatter` (attribute-less `<mx|fx:…>` tags,
/// problems ⇒ original text) plus byte-safety gates Royale
/// does not need (it rebuilds; the port re-emits): single
/// text/CDATA child (no gaps, no mixed segments), no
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
        return None; // gaps (comment/PI/element): verbatim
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
    // `mxml-indent-cdata` (Royale default true):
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
) -> TreeNode<String> {
    let options = tree_options();
    if is_script(node) {
        return match format_script_element(node, src, opts, depth) {
            Some(rebuilt) => raw_node(&rebuilt),
            None => raw_node(&src[node.range()]),
        };
    }
    // Metadata gated out falls through to normal lowering.
    if is_metadata(node)
        && let Some(rebuilt) = format_script_element(node, src, opts, depth)
    {
        return raw_node(&rebuilt);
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
    let attrs = attr_refs(&owned_attrs);
    let slice = &src[node.range()];
    let self_closing = slice.trim_end().ends_with("/>");
    if self_closing && !node.has_children() {
        return empty_element(qname, &attrs, &options);
    }
    let body = lower_children(node, src, opts, depth);
    element(qname, &attrs, body, &options)
}

fn lower_children(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
) -> Vec<TreeNode<String>> {
    let children: Vec<XmlNode<'_, '_>> = node.children().collect();
    let has_markup = children
        .iter()
        .any(|c| c.is_element() || c.is_comment() || c.is_pi());
    let has_text = children.iter().any(|c| {
        c.is_text()
            && (!c.text().unwrap_or("").trim().is_empty() || src[c.range()].contains("<![CDATA["))
    });
    let mut body: Vec<TreeNode<String>> = Vec::new();
    if has_markup && !has_text {
        // Element-only body: one child per line, close on its own.
        for child in &children {
            if child.is_text() {
                continue; // whitespace-only layout text
            }
            body.push(text(&format!("\n{}", indent(opts, depth + 1))));
            body.push(lower_node(child, src, opts, depth + 1));
        }
        body.push(text(&format!("\n{}", indent(opts, depth))));
    } else {
        // Text-only or mixed body: inline, values preserved.
        for child in &children {
            body.push(lower_node(child, src, opts, depth + 1));
        }
    }
    body
}

fn lower_node(
    node: &XmlNode<'_, '_>,
    src: &str,
    opts: &FormatOptions,
    depth: usize,
) -> TreeNode<String> {
    if node.is_element() {
        lower_element(node, src, opts, depth)
    } else if node.is_text() {
        let slice = &src[node.range()];
        if slice.contains("<![CDATA[") {
            raw_node(slice)
        } else {
            text(node.text().unwrap_or(""))
        }
    } else {
        // Comment or processing instruction: verbatim slice.
        raw_node(&src[node.range()])
    }
}
