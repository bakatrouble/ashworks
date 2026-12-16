//! Blank event-handler attribute values before the `{…}` binding scan.
//!
//! Java resolves an attribute against `type.getEvent(localPart)` before
//! property/binding handling (`DeclarationHandler.java:81-89`), and
//! event text is never checked for binding expressions because it is
//! ActionScript: "Using curly braces are allowed, because event values
//! are just ActionScript snippets and curly braces are part of the
//! language" (`AbstractBuilder.java:616-621`). `EVENT_ATTRS` membership
//! is the port's `getEvent` stand-in (see `flex-mxml` manifest notes):
//! a `{…}` span inside such a value (e.g. an anonymous function's body)
//! is code, not a binding. Custom `[Event]` names are not textually
//! resolvable here and fall through to the binding scan, as before.

use super::scrape::tag_end;

/// Blank (ASCII bytes to spaces, newlines kept) the values of every
/// attribute whose local name is a known event attribute, in the
/// already-masked markup text. Offsets and line numbers are preserved.
pub(crate) fn blank_event_values(buf: &mut [u8]) {
    let Ok(text) = std::str::from_utf8(buf) else {
        return;
    };
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' || matches!(bytes.get(i + 1), Some(b'/' | b'!' | b'?')) {
            i += 1;
            continue;
        }
        let Some(end) = tag_end(text, i) else {
            break;
        };
        collect_tag_values(text, i, end, &mut spans);
        i = end;
    }
    for (start, stop) in spans {
        for byte in &mut buf[start..stop] {
            if byte.is_ascii() && *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
}

/// Value spans of event attributes in one tag (`open..end`).
fn collect_tag_values(text: &str, open: usize, end: usize, spans: &mut Vec<(usize, usize)>) {
    let bytes = text.as_bytes();
    let mut pos = open + 1;
    // Tag name.
    while pos < end && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'>' && bytes[pos] != b'/'
    {
        pos += 1;
    }
    while pos < end {
        while pos < end && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= end || bytes[pos] == b'>' || bytes[pos] == b'/' {
            return;
        }
        let name_start = pos;
        while pos < end
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != b'='
            && bytes[pos] != b'>'
            && bytes[pos] != b'/'
        {
            pos += 1;
        }
        let name = &text[name_start..pos];
        while pos < end && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if bytes.get(pos) != Some(&b'=') {
            continue;
        }
        pos += 1;
        while pos < end && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let Some(quote) = bytes.get(pos).copied().filter(|&b| b == b'"' || b == b'\'') else {
            // Unquoted value (not well-formed XML): skip the token.
            while pos < end && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'>' {
                pos += 1;
            }
            continue;
        };
        pos += 1;
        let value_start = pos;
        // Same quote/escape tracking as `tag_end`.
        while pos < end {
            if bytes[pos] == b'\\' {
                pos += 2;
                continue;
            }
            if bytes[pos] == quote {
                break;
            }
            pos += 1;
        }
        if is_event_attr(name) {
            spans.push((value_start, pos.min(end)));
        }
        pos += 1;
    }
}

/// `type.getEvent(localPart)` stand-in: strip any namespace prefix and
/// state scope (`name.state`), then test the event table.
fn is_event_attr(name: &str) -> bool {
    let local = name.rsplit(':').next().unwrap_or(name);
    let base = local.split('.').next().unwrap_or(local);
    flex_mxml::r#gen::EVENT_ATTRS.contains(&base)
}
