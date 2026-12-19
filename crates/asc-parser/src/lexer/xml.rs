//! E4X literal probing plus entity/escape decoding.

use super::token::sat_u32;
use super::xml_scan::{scan_xml_content, scan_xml_markup_decl, scan_xml_open};

// ---------- E4X raw scanner (mirrors `parseXMLLiteral` + `Scanner` XML states) ----------

/// Raw XML scan segments: markup text vs `{…}` embedded expression source.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlSeg {
    /// Markup text with entities/escapes decoded.
    Text(String),
    /// Markup kept verbatim (comments, CDATA, processing instructions,
    /// `<!…>` declarations — none of which decode entities).
    Raw(String),
    /// A `{…}` embedded expression. `line`/`column`/`offset` are the absolute
    /// source position of the first character *inside* the `{`, so the
    /// parser can report snippet diagnostics at reference positions
    /// (`Parser.java:1459-1467` parses the snippet through the shared
    /// scanner, which keeps absolute `positionOfMark` coordinates).
    Code {
        text: String,
        line: u32,
        column: u32,
        offset: usize,
    },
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
pub enum XmlProbe {
    /// A literal: segments, whether it was a `<>…</>` list, the byte offset
    /// just past the closing `>` / `/>`, and the `kError_Lexical_NoMatchingTag`
    /// anchor when the reference parser would reach EOS still inside the
    /// element (`Parser.java:1240-1244`).
    Xml {
        segs: Vec<XmlSeg>,
        is_list: bool,
        end: usize,
        no_match: Option<XmlMark>,
    },
    /// No valid open tag — `<` is an operator, not XML.
    NotXml,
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

/// Why an open tag did not parse.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum XmlOpen {
    /// No tag name at all (fall back to `<` as an operator).
    NotXml,
    /// A tag started but is malformed (a real error, not a fallback).
    Bad(XmlScanError),
}

/// Scan one XML literal starting at `start` (which holds `<`). Structural
/// validation happens here so the parser only converts `{…}` sources into
/// expressions.
///
/// Text segments come back with XML entities (`&lt;` … `&#x…;`) and
/// `\\uXXXX` escapes decoded (mirroring the runtime `XML()` value; the one
/// deliberate fidelity caveat is `&quot;`/`&apos;` inside attribute values,
/// which decode in place and change quote pairing in the raw markup text).
///
/// Tag names are *not* compared: the reference `parseXMLElement`
/// (`Parser.java:1214-1268`) only matches token shapes (`<`, name, attrs,
/// `>`, `</`, name, `>`) and never checks that the close name equals the
/// open name. A mismatched close is accepted; the
/// `kError_Lexical_NoMatchingTag` diagnostic is emitted only when the
/// content scan reaches EOS before its `</` (`Parser.java:1240-1244`),
/// anchored at `positionOfMark` (`InputBuffer.java:459-470`).
///
/// A `<` with no valid open tag is `NotXml` (the caller falls back to `<`
/// as an operator). Anything past a valid open tag that fails is a hard
/// error.
pub fn scan_xml(src: &str, start: usize) -> Result<XmlProbe, XmlScanError> {
    if src.get(start..start + 1) != Some("<") {
        return Ok(XmlProbe::NotXml);
    }
    let mut out = Vec::new();
    let mut text = String::new();
    let mut mark = start;
    let is_list = src.get(start..start + 2) == Some("<>");
    // Top-level `<!--…-->`, `<![CDATA[…]]>`, `<?…?>`, `<!…>` literals (each
    // is a complete XML value on its own).
    if !is_list && let Some((seg, end)) = scan_xml_markup_decl(src, start)? {
        out.push(seg);
        return Ok(XmlProbe::Xml {
            segs: out,
            is_list: false,
            end,
            no_match: None,
        });
    }
    let mut pos = if is_list {
        start + 2
    } else {
        match scan_xml_open(src, start, &mut out, &mut text, &mut mark) {
            Ok((p, _name, self_closed)) => {
                if self_closed {
                    if !text.is_empty() {
                        out.push(XmlSeg::Text(std::mem::take(&mut text)));
                    }
                    decode_xml_texts(&mut out);
                    return Ok(XmlProbe::Xml {
                        segs: out,
                        is_list: false,
                        end: p,
                        no_match: None,
                    });
                }
                p
            }
            Err(XmlOpen::NotXml) => return Ok(XmlProbe::NotXml),
            Err(XmlOpen::Bad(msg)) => return Err(msg),
        }
    };
    let end = scan_xml_content(src, pos, &mut out, &mut text, &mut mark, 0)?;
    pos = end.pos;
    if !text.is_empty() {
        out.push(XmlSeg::Text(std::mem::take(&mut text)));
    }
    decode_xml_texts(&mut out);
    let (line, column) = line_col_at(src, mark);
    Ok(XmlProbe::Xml {
        segs: out,
        is_list,
        end: pos,
        no_match: if end.closed {
            None
        } else {
            Some(XmlMark {
                offset: mark,
                line,
                column,
            })
        },
    })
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

/// Decode entities/escapes in every text segment.
fn decode_xml_texts(out: &mut [XmlSeg]) {
    for seg in out.iter_mut() {
        if let XmlSeg::Text(t) = seg {
            *t = decode_xml_text(t);
        }
    }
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
