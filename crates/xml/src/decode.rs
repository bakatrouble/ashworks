//! Entity and `\uXXXX` decoding for scanned text runs and
//! attribute values, shared by the E4X probe and standalone
//! document parsing.

use crate::scan::XmlScanOptions;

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

/// Decode `text` per the scanner mode: entities always,
/// `\uXXXX` escapes only in E4X mode.
pub(crate) fn decode_with(s: &str, options: XmlScanOptions) -> String {
    if options.unicode_escapes {
        decode_xml_text(s)
    } else {
        decode_xml_entities(s)
    }
}

/// Decode XML entities only (`&lt;` `&gt;` `&amp;` `&quot;`
/// `&apos;`, `&#ddd;`, `&#xhhh;`); unknown entities stay raw.
/// This is the standalone-XML decoding (no `\uXXXX` escapes).
#[must_use]
pub fn decode_xml_entities(s: &str) -> String {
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
