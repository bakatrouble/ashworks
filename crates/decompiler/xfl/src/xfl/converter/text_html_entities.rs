// SPDX-License-Identifier: LGPL-3.0-or-later
/// Decode the XML entities a Flash HTML text carries
/// (`&amp;`/`&lt;`/`&gt;`/`&quot;`/`&apos;`/`&nbsp;`
/// and numeric references; the Java SAX parser
/// decodes them before `characters()`).
pub(super) fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let Some(end) = tail.find(';') else {
            out.push('&');
            rest = tail;
            break;
        };
        let entity = &tail[..end];
        let decoded: Option<String> = match entity {
            "amp" => Some("&".to_string()),
            "lt" => Some("<".to_string()),
            "gt" => Some(">".to_string()),
            "quot" => Some("\"".to_string()),
            "apos" => Some("'".to_string()),
            "nbsp" => Some("\u{a0}".to_string()),
            _ => {
                let num = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"));
                let parsed = match num {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => entity.strip_prefix('#').and_then(|d| d.parse().ok()),
                };
                parsed.and_then(char::from_u32).map(|c| c.to_string())
            }
        };
        if let Some(decoded) = decoded {
            out.push_str(&decoded);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}
/// Tag attrs of one `<...>` body: `(name, value)`
/// pairs, values entity-decoded.
pub(super) fn tag_attrs(body: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let mut s = body;
    loop {
        s = s.trim_start();
        let Some(eq) = s.find('=') else { break };
        let name = s[..eq].trim().to_string();
        let rest = s[eq + 1..].trim_start();
        if rest.starts_with('"') || rest.starts_with('\'') {
            let quote = rest.as_bytes()[0] as char;
            let Some(end) = rest[1..].find(quote) else {
                break;
            };
            attrs.push((name, decode_entities(&rest[1..=end])));
            s = &rest[end + 2..];
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            attrs.push((name, decode_entities(&rest[..end])));
            s = &rest[end..];
        }
    }
    attrs
}
pub(super) fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}
