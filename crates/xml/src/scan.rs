//! E4X literal probing plus entity/escape decoding.

use crate::content::{element_recovered, scan_xml_content};
use crate::tag::{OpenTag, scan_xml_markup_decl, scan_xml_open};
use ash_ast::xml::{XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode, XmlRange};

// ---------- E4X tree scanner (mirrors `parseXMLLiteral` + `Scanner` XML states) ----------

/// One `{…}` embedded expression source: the hole payload the
/// scanner leaves in the tree. `line`/`column`/`offset` are the absolute
/// source position of the first character *inside* the `{`, so the
/// parser can report snippet diagnostics at reference positions
/// (`Parser.java:1459-1467` parses the snippet through the shared
/// scanner, which keeps absolute `positionOfMark` coordinates).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlCode {
    pub text: String,
    pub line: u32,
    pub column: u32,
    pub offset: usize,
}

/// `positionOfMark` for an unterminated literal: the first character of the
/// last token scanned by the reference's `start_state` (`Scanner.java:431`
/// `mark()`; `xmltext_state` at `Scanner.java:1276-1312` never marks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XmlMark {
    pub offset: usize,
    pub line: u32,
    pub column: u32,
}

/// Outcome of probing for an XML literal at `<`.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlProbe<H> {
    /// A literal: the scanned tree, whether it was a `<>…</>` list, the
    /// byte offset just past the closing `>` / `/>`, and the
    /// `kError_Lexical_NoMatchingTag` anchor when the reference parser
    /// would reach EOS still inside the element (`Parser.java:1240-1244`).
    Xml {
        doc: XmlDoc<H>,
        is_list: bool,
        end: usize,
        no_match: Option<XmlMark>,
    },
    /// No valid open tag — `<` is an operator, not XML.
    NotXml,
}

/// Scanner modes. [`XmlScanOptions::E4X`] is the AS3 E4X literal
/// mode (the default): `\uXXXX` escapes decode alongside XML
/// entities, `{…}` embeds become holes, and `<!…>` declarations
/// are rejected. [`XmlScanOptions::STANDALONE`] is plain XML:
/// entities only, `{`/`}` are ordinary text, and `<!…>`
/// declarations become [`XmlNode::Decl`](ash_ast::xml::XmlNode::Decl)
/// nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XmlScanOptions {
    /// Decode `\uXXXX` escapes in text and attribute values.
    pub unicode_escapes: bool,
    /// Treat `{…}` as embedded-expression holes.
    pub embedded_holes: bool,
    /// Accept `<!…>` declarations as verbatim nodes.
    pub declarations: bool,
}

impl XmlScanOptions {
    /// E4X literal mode (embedded expressions, `\uXXXX` decoding).
    pub const E4X: Self = Self {
        unicode_escapes: true,
        embedded_holes: true,
        declarations: false,
    };

    /// Standalone XML mode (plain text, declarations accepted).
    pub const STANDALONE: Self = Self {
        unicode_escapes: false,
        embedded_holes: false,
        declarations: true,
    };
}

impl Default for XmlScanOptions {
    /// The E4X mode, keeping [`scan_xml`] behavior unchanged.
    fn default() -> Self {
        Self::E4X
    }
}

/// Why an open tag did not parse.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum XmlOpen {
    /// No tag name at all (fall back to `<` as an operator).
    NotXml,
    /// A tag started but is malformed (a real error, not a fallback).
    Bad(XmlScanError),
}

/// Why an XML literal scan failed past a valid open tag. `at` is the
/// byte offset where the failure was detected (the lexer anchors its
/// diagnostic at the `<` that opened the literal, so `at` is for
/// callers that probe the scanner directly). `Display` keeps the
/// historic message text verbatim.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum XmlScanError {
    /// `kError_Lexical_SyntaxError` shape (unterminated markup
    /// section, stray `<!…>`, …).
    #[error("Syntax error.")]
    Syntax { at: usize },
    /// No XML name where one is required.
    #[error("invalid xml name")]
    InvalidName { at: usize },
    /// Input ended inside an open tag.
    #[error("unterminated XML literal")]
    UnterminatedLiteral { at: usize },
    /// Attribute name missing in an open tag.
    #[error("expected attribute name or `>` in XML tag")]
    ExpectedAttributeName { at: usize },
    /// Attribute value is neither a quoted string nor `{expression}`.
    #[error("expected string or `{{expression}}` for XML attribute value")]
    ExpectedAttributeValue { at: usize },
    /// `</` not followed by a tag name.
    #[error("expected tag name in XML close tag")]
    ExpectedCloseTagName { at: usize },
    /// Close tag not terminated by `>`.
    #[error("expected `>` to close XML tag")]
    ExpectedCloseTagEnd { at: usize },
    /// Element nesting past the scanner's depth cap.
    #[error("XML literal nesting too deep")]
    NestingTooDeep { at: usize },
    /// `{…}` embedded expression never closed (or its block comment
    /// never terminated).
    #[error("unterminated `{{…}}` in XML literal")]
    UnterminatedEmbedded { at: usize },
    /// `{…}` embedded expression nesting past the scanner's cap.
    #[error("embedded expression nesting too deep")]
    EmbeddedNestingTooDeep { at: usize },
    /// Quoted attribute value never closed.
    #[error("unterminated string in XML tag")]
    UnterminatedQuoted { at: usize },
}

/// Scan one XML literal starting at `start` (which holds `<`),
/// leaving embedded `{…}` sources as [`XmlCode`] holes. Structural
/// validation happens here so the parser only converts hole sources
/// into expressions.
///
/// Text runs and attribute values come back entity/`\\uXXXX`-decoded
/// (mirroring the runtime `XML()` value; the one deliberate fidelity
/// caveat is `&quot;`/`&apos;` inside attribute values, which decode
/// in place and change quote pairing — the decoded text no longer
/// remembers which quotes were entities).
///
/// Tag names are *not* compared for acceptance: the reference
/// `parseXMLElement` (`Parser.java:1214-1268`) only matches token
/// shapes (`<`, name, attrs, `>`, `</`, name, `>`) and never checks
/// that the close name equals the open name (a mismatch is recorded
/// as `recovered` on the element). The
/// `kError_Lexical_NoMatchingTag` diagnostic is emitted only when
/// the content scan reaches EOS before its `</`
/// (`Parser.java:1240-1244`), anchored at `positionOfMark`
/// (`InputBuffer.java:459-470`).
///
/// A `<` with no valid open tag is `NotXml` (the caller falls back to `<`
/// as an operator). Anything past a valid open tag that fails is a hard
/// error.
pub fn scan_xml(src: &str, start: usize) -> Result<XmlProbe<XmlCode>, XmlScanError> {
    scan_xml_with_holes(src, start, &mut |code| code)
}

/// [`scan_xml`] with a caller-supplied hole mapping: each `{…}`
/// source becomes `holes(XmlCode)` in document order.
pub fn scan_xml_with_holes<H>(
    src: &str,
    start: usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
) -> Result<XmlProbe<H>, XmlScanError> {
    scan_xml_with_options(src, start, XmlScanOptions::E4X, holes)
}

/// [`scan_xml_with_holes`] under explicit scanner [`XmlScanOptions`].
pub fn scan_xml_with_options<H>(
    src: &str,
    start: usize,
    options: XmlScanOptions,
    holes: &mut dyn FnMut(XmlCode) -> H,
) -> Result<XmlProbe<H>, XmlScanError> {
    if src.get(start..start + 1) != Some("<") {
        return Ok(XmlProbe::NotXml);
    }
    let mut mark = start;
    let is_list = src.get(start..start + 2) == Some("<>");
    // Top-level `<!--…-->`, `<![CDATA[…]]>`, `<?…?>` literals (each
    // is a complete XML value on its own).
    if !is_list && let Some((node, end)) = scan_xml_markup_decl(src, start, options)? {
        let span = range_at(src, start, end);
        return Ok(XmlProbe::Xml {
            doc: XmlDoc { root: node, span },
            is_list: false,
            end,
            no_match: None,
        });
    }
    if is_list {
        return scan_fragment_probe(src, start, &mut mark, holes, options);
    }
    let open = match scan_xml_open(src, start, &mut mark, holes, options) {
        Ok(open) => open,
        Err(XmlOpen::NotXml) => return Ok(XmlProbe::NotXml),
        Err(XmlOpen::Bad(msg)) => return Err(msg),
    };
    scan_element_probe(src, start, open, &mut mark, holes, options)
}

/// The `kError_Lexical_NoMatchingTag` anchor at `mark`, when the
/// content scan reached EOS unclosed.
fn no_match_mark(src: &str, closed: bool, mark: usize) -> Option<XmlMark> {
    if closed {
        return None;
    }
    let (line, column) = line_col_at(src, mark);
    Some(XmlMark {
        offset: mark,
        line,
        column,
    })
}

/// A `<>…</>` fragment literal starting at `start`.
fn scan_fragment_probe<H>(
    src: &str,
    start: usize,
    mark: &mut usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
    options: XmlScanOptions,
) -> Result<XmlProbe<H>, XmlScanError> {
    let content = scan_xml_content(src, start + 2, mark, 0, holes, options)?;
    let closed = content.closed;
    let recovered = !closed || !matches!(content.close_name, Some(XmlName::Empty));
    let end = content.end;
    let span = range_at(src, start, end);
    let no_match = no_match_mark(src, closed, *mark);
    Ok(XmlProbe::Xml {
        doc: XmlDoc {
            root: XmlNode::Fragment(Box::new(XmlFragment {
                children: content.children,
                close_name: content.close_name,
                recovered,
                span,
            })),
            span,
        },
        is_list: true,
        end,
        no_match,
    })
}

/// One element literal from its scanned open tag at `start`.
fn scan_element_probe<H>(
    src: &str,
    start: usize,
    open: OpenTag<H>,
    mark: &mut usize,
    holes: &mut dyn FnMut(XmlCode) -> H,
    options: XmlScanOptions,
) -> Result<XmlProbe<H>, XmlScanError> {
    if open.self_closed {
        let end = open.end;
        let span = range_at(src, start, end);
        return Ok(XmlProbe::Xml {
            doc: XmlDoc {
                root: XmlNode::Element(Box::new(XmlElement {
                    name: open.name,
                    attrs: open.attrs,
                    children: Vec::new(),
                    self_closing: true,
                    close_name: None,
                    recovered: false,
                    span,
                })),
                span,
            },
            is_list: false,
            end,
            no_match: None,
        });
    }
    let open_name = &open.name;
    let content = scan_xml_content(src, open.end, mark, 0, holes, options)?;
    let recovered = element_recovered(open_name, content.close_name.as_ref(), content.closed);
    let end = content.end;
    let span = range_at(src, start, end);
    let no_match = no_match_mark(src, content.closed, *mark);
    Ok(XmlProbe::Xml {
        doc: XmlDoc {
            root: XmlNode::Element(Box::new(XmlElement {
                name: open.name,
                attrs: open.attrs,
                children: content.children,
                self_closing: false,
                close_name: content.close_name,
                recovered,
                span,
            })),
            span,
        },
        is_list: false,
        end,
        no_match,
    })
}

fn sat_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Byte range + line/column of `start..end` in `src`.
pub(crate) fn range_at(src: &str, start: usize, end: usize) -> XmlRange {
    let (line, column) = line_col_at(src, start);
    XmlRange::new(start, end, line, column)
}

/// 1-based line and column of `offset` in `src` (clamped to its end).
pub(crate) fn line_col_at(src: &str, offset: usize) -> (u32, u32) {
    let prefix = &src[..offset.min(src.len())];
    let line = sat_u32(prefix.bytes().filter(|&b| b == b'\n').count()) + 1;
    let column = prefix
        .rfind('\n')
        .map_or(sat_u32(prefix.chars().count()) + 1, |nl| {
            sat_u32(prefix[nl + 1..].chars().count()) + 1
        });
    (line, column)
}

pub use crate::decode::{decode_xml_entities, decode_xml_text};
