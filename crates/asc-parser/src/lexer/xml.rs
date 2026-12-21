//! E4X literal probing plus entity/escape decoding.

use super::token::sat_u32;
use super::xml_content::{element_recovered, scan_xml_content};
use super::xml_scan::{OpenTag, scan_xml_markup_decl, scan_xml_open};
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
    if src.get(start..start + 1) != Some("<") {
        return Ok(XmlProbe::NotXml);
    }
    let mut mark = start;
    let is_list = src.get(start..start + 2) == Some("<>");
    // Top-level `<!--…-->`, `<![CDATA[…]]>`, `<?…?>` literals (each
    // is a complete XML value on its own).
    if !is_list && let Some((node, end)) = scan_xml_markup_decl(src, start)? {
        let span = range_at(src, start, end);
        return Ok(XmlProbe::Xml {
            doc: XmlDoc { root: node, span },
            is_list: false,
            end,
            no_match: None,
        });
    }
    if is_list {
        return scan_fragment_probe(src, start, &mut mark, holes);
    }
    let open = match scan_xml_open(src, start, &mut mark, holes) {
        Ok(open) => open,
        Err(XmlOpen::NotXml) => return Ok(XmlProbe::NotXml),
        Err(XmlOpen::Bad(msg)) => return Err(msg),
    };
    scan_element_probe(src, start, open, &mut mark, holes)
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
) -> Result<XmlProbe<H>, XmlScanError> {
    let content = scan_xml_content(src, start + 2, mark, 0, holes)?;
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
    let content = scan_xml_content(src, open.end, mark, 0, holes)?;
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

/// Decode XML entities and `\uXXXX` escapes in one E4X markup-text run.
///
/// Entities (`&lt;` `&gt;` `&amp;` `&quot;` `&apos;`, `&#ddd;`, `&#xhhh;`)
/// mirror the value the runtime `XML()` constructor would expose for text
/// content; `\uXXXX` mirrors `Scanner`'s `substringReplaceUnicodeEscapes`
/// over `XMLTEXT_TOKEN`. Unknown entities and malformed escapes are kept
/// raw. Caveat: `&quot;`/`&apos;` inside attribute values decode in place,
/// changing quote pairing in the raw markup text (documented; no pass
/// re-parses the markup today).
#[must_use]
pub fn decode_xml_text(s: &str) -> String {
    decode_unicode_escapes(&decode_xml_entities(s))
}

fn decode_xml_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[..=semi];
        let decoded = match entity {
            "&lt;" => Some("<".to_string()),
            "&gt;" => Some(">".to_string()),
            "&amp;" => Some("&".to_string()),
            "&quot;" => Some("\"".to_string()),
            "&apos;" => Some("'".to_string()),
            _ if entity.starts_with("&#") && entity.len() > 3 => {
                let body = &entity[2..entity.len() - 1];
                let cp = if let Some(hex) = body.strip_prefix(['x', 'X']) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    body.parse::<u32>().ok()
                };
                cp.and_then(char::from_u32).map(|c| c.to_string())
            }
            _ => None,
        };
        match decoded {
            Some(d) => out.push_str(&d),
            None => out.push_str(entity),
        }
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn decode_unicode_escapes(s: &str) -> String {
    if !s.contains("\\u") {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(idx) = rest.find("\\u") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 2..];
        if after.len() >= 4 && after.as_bytes()[..4].iter().all(u8::is_ascii_hexdigit) {
            let cp = u32::from_str_radix(&after[..4], 16).unwrap_or(0xFFFD);
            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
            rest = &after[4..];
        } else {
            out.push_str("\\u");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}
