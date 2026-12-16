//! E4X literal probing plus entity/escape decoding.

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
    Code(String),
}

/// Outcome of probing for an XML literal at `<`.
#[derive(Clone, Debug, PartialEq)]
pub enum XmlProbe {
    /// A literal: segments, whether it was a `<>…</>` list, and the byte
    /// offset just past the closing `>` / `/>`.
    Xml(Vec<XmlSeg>, bool, usize),
    /// No valid open tag — `<` is an operator, not XML.
    NotXml,
}

/// Why an open tag did not parse.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum XmlOpen {
    /// No tag name at all (fall back to `<` as an operator).
    NotXml,
    /// A tag started but is malformed (a real error, not a fallback).
    Bad(String),
}

/// Scan one XML literal starting at `start` (which holds `<`). Structural
/// validation happens here so the parser only converts `{…}` sources into
/// expressions.
///
/// Text segments come back with XML entities (`&lt;` … `&#x…;`) and
/// `\\uXXXX` escapes decoded (mirroring the runtime `XML()` value; the one
/// deliberate fidelity caveat is `&quot;`/`&apos;` inside attribute values,
/// which decode in place and change quote pairing in the raw markup text).
/// Open/close tag names are compared; a mismatch is an error (mirrors
/// `kError_Lexical_NoMatchingTag`).
///
/// A `<` with no valid open tag is `NotXml` (the caller falls back to `<`
/// as an operator — this covers `new <int>[…]` and generics-ish shapes in
/// the positions the `.<`/`new <` guards do not). Anything past a valid
/// open tag that fails is a hard error.
pub fn scan_xml(src: &str, start: usize) -> Result<XmlProbe, String> {
    scan_xml_with_recovery(src, start, &mut None)
}

/// Record a safe recovery boundary after a mismatched outer closing tag.
pub(crate) fn scan_xml_with_recovery(
    src: &str,
    start: usize,
    recovery_end: &mut Option<usize>,
) -> Result<XmlProbe, String> {
    if src.get(start..start + 1) != Some("<") {
        return Ok(XmlProbe::NotXml);
    }
    let mut out = Vec::new();
    let mut text = String::new();
    let is_list = src.get(start..start + 2) == Some("<>");
    // Top-level `<!--…-->`, `<![CDATA[…]]>`, `<?…?>`, `<!…>` literals (each
    // is a complete XML value on its own).
    if !is_list {
        if let Some((seg, end)) = scan_xml_markup_decl(src, start)? {
            out.push(seg);
            return Ok(XmlProbe::Xml(out, false, end));
        }
    }
    let (mut pos, open_name) = if is_list {
        (start + 2, None)
    } else {
        match scan_xml_open(src, start, &mut out, &mut text) {
            Ok((p, name, self_closed)) => {
                if self_closed {
                    if !text.is_empty() {
                        out.push(XmlSeg::Text(std::mem::take(&mut text)));
                    }
                    decode_xml_texts(&mut out);
                    return Ok(XmlProbe::Xml(out, false, p));
                }
                (p, name)
            }
            Err(XmlOpen::NotXml) => return Ok(XmlProbe::NotXml),
            Err(XmlOpen::Bad(msg)) => return Err(msg),
        }
    };
    pos = scan_xml_content(
        src,
        pos,
        &mut out,
        &mut text,
        open_name.as_deref(),
        0,
        recovery_end,
    )?;
    if !text.is_empty() {
        out.push(XmlSeg::Text(std::mem::take(&mut text)));
    }
    decode_xml_texts(&mut out);
    Ok(XmlProbe::Xml(out, is_list, pos))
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
