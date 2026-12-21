//! E4X element content scanning: everything between an open tag
//! and its matching-shaped close tag, building the shared XML
//! tree's children (split from `xml_scan` for the layout cap).

use crate::decode::decode_with;
use crate::scan::{XmlCode, XmlOpen, XmlScanError, XmlScanOptions, range_at};
use crate::tag::{
    make_hole, scan_embedded, scan_markup_node, scan_xml_name, scan_xml_open, skip_xml_ws,
};
use ash_ast::xml::{XmlElement, XmlName, XmlNode, XmlQName};

/// A running character-data run (flushed as one decoded text node).
struct TextRun {
    text: String,
    start: Option<usize>,
}

impl TextRun {
    fn new() -> Self {
        Self {
            text: String::new(),
            start: None,
        }
    }

    fn push(&mut self, ch: char, at: usize) {
        if self.start.is_none() {
            self.start = Some(at);
        }
        self.text.push(ch);
    }

    fn flush<H>(
        &mut self,
        children: &mut Vec<XmlNode<H>>,
        src: &str,
        end: usize,
        options: XmlScanOptions,
    ) {
        if let Some(start) = self.start.take().filter(|_| !self.text.is_empty()) {
            let decoded = decode_with(&self.text, options);
            self.text.clear();
            children.push(XmlNode::Text {
                decoded,
                span: range_at(src, start, end),
            });
        } else {
            self.text.clear();
        }
    }
}

/// How the content scan finished (`Parser.java:1232-1260`).
pub(crate) struct Content<H> {
    pub(crate) children: Vec<XmlNode<H>>,
    /// Close-tag name as written (`Empty` for `</>`); `None` when
    /// EOS was reached inside the element.
    pub(crate) close_name: Option<XmlName<H>>,
    /// Offset just past the close `>`, or the EOS offset.
    pub(crate) end: usize,
    /// `true` when a `</…>` closed the element, `false` when EOS was
    /// reached inside it (`kError_Lexical_NoMatchingTag`).
    pub(crate) closed: bool,
}

/// Maximum nested-element depth in one XML literal (the content scanner
/// recurses per element; 256 is far beyond real markup).
const MAX_XML_DEPTH: u32 = 256;

/// Whether an open/close name pair counts as recovered (mismatched,
/// empty, or computed against a written name).
fn names_recovered<H>(open: &XmlName<H>, close: Option<&XmlName<H>>, closed: bool) -> bool {
    if !closed {
        return true;
    }
    match (open, close) {
        (XmlName::Named(a), Some(XmlName::Named(b))) => a != b,
        (XmlName::Computed(_), Some(XmlName::Computed(_))) => false,
        _ => true,
    }
}

/// Scan one `</…>` close at `pos` (which holds `</`), if present:
/// the decided content end (`</>` empty, written, or computed name).
fn scan_close_tag<H>(
    src: &str,
    pos: &mut usize,
    mark: &mut usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
    children: &mut Vec<XmlNode<H>>,
    run: &mut TextRun,
    options: XmlScanOptions,
) -> Result<Option<Content<H>>, XmlScanError> {
    if src.get(*pos..*pos + 2) != Some("</") {
        return Ok(None);
    }
    run.flush(children, src, *pos, options);
    *mark = *pos;
    *pos += 2;
    skip_xml_ws(src, pos);
    if src.get(*pos..*pos + 1) == Some(">") {
        // `</>` — tolerated empty close (mirrors Java's
        // `kError_MissingXMLTagName`-then-continue path).
        return Ok(Some(Content {
            children: std::mem::take(children),
            close_name: Some(XmlName::Empty),
            end: *pos + 1,
            closed: true,
        }));
    }
    let close_name = if options.embedded_holes && src.get(*pos..*pos + 1) == Some("{") {
        let (code, end) = scan_embedded(src, *pos, mark)?;
        let hole = make_hole(src, code, *pos + 1, holes);
        *pos = end;
        XmlName::Computed(hole)
    } else {
        let name_at = *pos;
        let raw = scan_xml_name(src, pos)?;
        *mark = name_at;
        XmlName::Named(XmlQName::from_written(&raw))
    };
    skip_xml_ws(src, pos);
    if src.get(*pos..*pos + 1) != Some(">") {
        return Err(XmlScanError::ExpectedCloseTagEnd { at: *pos });
    }
    *mark = *pos;
    Ok(Some(Content {
        children: std::mem::take(children),
        close_name: Some(close_name),
        end: *pos + 1,
        closed: true,
    }))
}

/// Element content up to its `</…>` (mirrors `parseXMLElementContent`,
/// `Parser.java:1446-1493`); comments, CDATA, and processing instructions
/// become raw nodes. The close tag name is *not* compared with the open
/// name for acceptance: `parseXMLElement` (`Parser.java:1245-1259`) only
/// matches token shapes and accepts whatever name follows `</` (the
/// mismatch is recorded as `recovered` by the caller). Reaching EOS
/// inside the element is a normal return with `closed: false`, which
/// the caller turns into `kError_Lexical_NoMatchingTag` at
/// `positionOfMark` (`Parser.java:1240-1244`).
pub(crate) fn scan_xml_content<H>(
    src: &str,
    mut pos: usize,
    mark: &mut usize,
    depth: u32,
    holes: &mut dyn FnMut(XmlCode) -> H,
    options: XmlScanOptions,
) -> Result<Content<H>, XmlScanError> {
    if depth > MAX_XML_DEPTH {
        return Err(XmlScanError::NestingTooDeep { at: pos });
    }
    let mut children: Vec<XmlNode<H>> = Vec::new();
    let mut run = TextRun::new();
    loop {
        if let Some(content) =
            scan_close_tag(src, &mut pos, mark, holes, &mut children, &mut run, options)?
        {
            return Ok(content);
        }
        if let Some((node, end)) = scan_markup_node(src, pos, options)? {
            run.flush(&mut children, src, pos, options);
            children.push(node);
            pos = end;
            continue;
        }
        if src.get(pos..pos + 1) == Some("<") {
            // A nested `<` always opens an element here (bare `<` must be
            // `&lt;` in XML); an open-tag failure is malformed, not a
            // fallback.
            run.flush(&mut children, src, pos, options);
            let element_start = pos;
            let open = scan_xml_open(src, pos, mark, holes, options).map_err(|e| match e {
                XmlOpen::NotXml => XmlScanError::InvalidName { at: pos },
                XmlOpen::Bad(msg) => msg,
            })?;
            if open.self_closed {
                pos = open.end;
                children.push(XmlNode::Element(Box::new(XmlElement {
                    name: open.name,
                    attrs: open.attrs,
                    children: Vec::new(),
                    self_closing: true,
                    close_name: None,
                    recovered: false,
                    span: range_at(src, element_start, pos),
                })));
            } else {
                let content = scan_xml_content(src, open.end, mark, depth + 1, holes, options)?;
                let recovered =
                    names_recovered(&open.name, content.close_name.as_ref(), content.closed);
                pos = content.end;
                children.push(XmlNode::Element(Box::new(XmlElement {
                    name: open.name,
                    attrs: open.attrs,
                    children: content.children,
                    self_closing: false,
                    close_name: content.close_name,
                    recovered,
                    span: range_at(src, element_start, pos),
                })));
            }
            continue;
        }
        if options.embedded_holes && src.get(pos..pos + 1) == Some("{") {
            let (code, end) = scan_embedded(src, pos, mark)?;
            run.flush(&mut children, src, pos, options);
            children.push(XmlNode::Hole(make_hole(src, code, pos + 1, holes)));
            pos = end;
            continue;
        }
        if pos >= src.len() {
            // Not an error here: `parseXMLElement` reports
            // `kError_Lexical_NoMatchingTag` at `positionOfMark`.
            run.flush(&mut children, src, pos, options);
            return Ok(Content {
                children,
                close_name: None,
                end: pos,
                closed: false,
            });
        }
        let Some(ch) = src.get(pos..).and_then(|s| s.chars().next()) else {
            run.flush(&mut children, src, pos, options);
            return Ok(Content {
                children,
                close_name: None,
                end: pos,
                closed: false,
            });
        };
        run.push(ch, pos);
        pos += ch.len_utf8();
    }
}

/// Names-recovered check for a just-scanned element whose open tag
/// was consumed by [`scan_xml_open`]; exported for the top-level
/// element assembly in `xml.rs`.
pub(crate) fn element_recovered<H>(
    open: &XmlName<H>,
    close: Option<&XmlName<H>>,
    closed: bool,
) -> bool {
    names_recovered(open, close, closed)
}
