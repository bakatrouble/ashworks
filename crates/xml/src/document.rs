//! Standalone XML document/fragment parsing over the same
//! scanner: prolog/epilog markup (PIs, comments, `<!…>`
//! declarations), one root element, trailing misc, and bare
//! text are collected as top-level nodes with source ranges.
//! A single-node document keeps that node as its root; anything
//! else becomes a [`XmlFragment`] root holding every top-level
//! node (the standalone printer renders it without the E4X
//! `<>…</>` markers).

use crate::content::{element_recovered, scan_xml_content};
use crate::decode::decode_with;
use crate::scan::{XmlCode, XmlOpen, XmlScanError, XmlScanOptions, range_at};
use crate::tag::{make_hole, scan_embedded, scan_markup_node, scan_xml_open};
use ash_ast::xml::{XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode};

/// Parse a standalone XML document: misc markup and text around
/// one root element, entity-decoded, `{…}` treated as text.
/// Holes never occur; the payload type is [`XmlCode`] for shape
/// uniformity with the E4X probe.
pub fn parse_document(src: &str) -> Result<XmlDoc<XmlCode>, XmlScanError> {
    parse_document_with_options(src, XmlScanOptions::STANDALONE, &mut |code| code)
}

/// [`parse_document`] under explicit scanner options and hole
/// mapping (for callers that probe standalone input with the
/// E4X scanner's hole recording).
pub fn parse_document_with_options<H>(
    src: &str,
    options: XmlScanOptions,
    holes: &mut dyn FnMut(XmlCode) -> H,
) -> Result<XmlDoc<H>, XmlScanError> {
    let mut nodes = scan_nodes(src, options, holes)?;
    let span = range_at(src, 0, src.len());
    if nodes.len() == 1 {
        let root = nodes.remove(0);
        return Ok(XmlDoc { root, span });
    }
    Ok(XmlDoc {
        root: XmlNode::Fragment(Box::new(XmlFragment {
            children: nodes,
            close_name: None,
            recovered: false,
            span,
        })),
        span,
    })
}

/// Parse standalone XML content (the inside of an element, or a
/// text/markup sequence) into top-level nodes, entity-decoded.
pub fn parse_fragment(src: &str) -> Result<Vec<XmlNode<XmlCode>>, XmlScanError> {
    scan_nodes(src, XmlScanOptions::STANDALONE, &mut |code| code)
}

/// Top-level node loop shared by documents and fragments:
/// markup nodes, elements/fragments, holes (E4X options), and
/// decoded text runs, in source order.
fn scan_nodes<H>(
    src: &str,
    options: XmlScanOptions,
    holes: &mut dyn FnMut(XmlCode) -> H,
) -> Result<Vec<XmlNode<H>>, XmlScanError> {
    let mut nodes: Vec<XmlNode<H>> = Vec::new();
    let mut pos = 0usize;
    let mut mark = 0usize;
    let mut text = String::new();
    let mut text_start: Option<usize> = None;
    while pos < src.len() {
        if src.get(pos..pos + 2) == Some("</") {
            flush_text(&mut nodes, src, &mut text, &mut text_start, pos, options);
            return Err(XmlScanError::Syntax { at: pos });
        }
        if let Some((node, end)) = scan_markup_node(src, pos, options)? {
            flush_text(&mut nodes, src, &mut text, &mut text_start, pos, options);
            nodes.push(node);
            pos = end;
            continue;
        }
        if src.get(pos..pos + 1) == Some("<") {
            flush_text(&mut nodes, src, &mut text, &mut text_start, pos, options);
            let (node, end) = scan_top_element(src, pos, &mut mark, holes, options)?;
            nodes.push(node);
            pos = end;
            continue;
        }
        if options.embedded_holes && src.get(pos..pos + 1) == Some("{") {
            let (code, end) = scan_embedded(src, pos, &mut mark)?;
            flush_text(&mut nodes, src, &mut text, &mut text_start, pos, options);
            nodes.push(XmlNode::Hole(make_hole(src, code, pos + 1, holes)));
            pos = end;
            continue;
        }
        let ch = src[pos..]
            .chars()
            .next()
            .ok_or(XmlScanError::Syntax { at: pos })?;
        if text_start.is_none() {
            text_start = Some(pos);
        }
        text.push(ch);
        pos += ch.len_utf8();
    }
    flush_text(&mut nodes, src, &mut text, &mut text_start, pos, options);
    Ok(nodes)
}

fn flush_text<H>(
    nodes: &mut Vec<XmlNode<H>>,
    src: &str,
    text: &mut String,
    text_start: &mut Option<usize>,
    end: usize,
    options: XmlScanOptions,
) {
    if let Some(start) = text_start.take().filter(|_| !text.is_empty()) {
        nodes.push(XmlNode::Text {
            decoded: decode_with(text, options),
            span: range_at(src, start, end),
        });
    }
    text.clear();
}

/// One top-level element or `<>…</>` fragment at `pos` (`<`).
fn scan_top_element<H>(
    src: &str,
    pos: usize,
    mark: &mut usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
    options: XmlScanOptions,
) -> Result<(XmlNode<H>, usize), XmlScanError> {
    if src.get(pos..pos + 2) == Some("<>") {
        let content = scan_xml_content(src, pos + 2, mark, 0, holes, options)?;
        let recovered = !content.closed || !matches!(content.close_name, Some(XmlName::Empty));
        let span = range_at(src, pos, content.end);
        return Ok((
            XmlNode::Fragment(Box::new(XmlFragment {
                children: content.children,
                close_name: content.close_name,
                recovered,
                span,
            })),
            content.end,
        ));
    }
    let open = scan_xml_open(src, pos, mark, holes, options).map_err(|e| match e {
        XmlOpen::NotXml => XmlScanError::InvalidName { at: pos },
        XmlOpen::Bad(msg) => msg,
    })?;
    if open.self_closed {
        let span = range_at(src, pos, open.end);
        return Ok((
            XmlNode::Element(Box::new(XmlElement {
                name: open.name,
                attrs: open.attrs,
                children: Vec::new(),
                self_closing: true,
                close_name: None,
                recovered: false,
                span,
            })),
            open.end,
        ));
    }
    let content = scan_xml_content(src, open.end, mark, 0, holes, options)?;
    let recovered = element_recovered(&open.name, content.close_name.as_ref(), content.closed);
    let span = range_at(src, pos, content.end);
    Ok((
        XmlNode::Element(Box::new(XmlElement {
            name: open.name,
            attrs: open.attrs,
            children: content.children,
            self_closing: false,
            close_name: content.close_name,
            recovered,
            span,
        })),
        content.end,
    ))
}
