//! `.properties` line splitting and escape handling (`parse_properties` helpers).

use std::fmt::Write;

pub(crate) fn split_property_line(line: &str) -> Option<(String, String)> {
    let bytes: Vec<char> = line.chars().collect();
    let mut i = 0;
    // Skip leading whitespace (already trimmed on continuations).
    while i < bytes.len() && (bytes[i] == ' ' || bytes[i] == '\t' || bytes[i] == '\u{000C}') {
        i += 1;
    }
    let mut key = String::new();
    let mut sep_at: Option<usize> = None;
    let mut j = i;
    while j < bytes.len() {
        let c = bytes[j];
        if c == '\\' {
            // Escaped char belongs to the key.
            key.push(c);
            if j + 1 < bytes.len() {
                key.push(bytes[j + 1]);
                j += 2;
            } else {
                j += 1;
            }
            continue;
        }
        if c == '=' || c == ':' {
            sep_at = Some(j);
            break;
        }
        if c == ' ' || c == '\t' || c == '\u{000C}' {
            sep_at = Some(j);
            break;
        }
        key.push(c);
        j += 1;
    }
    let Some(sep) = sep_at else {
        if key.is_empty() {
            return None;
        }
        return Some((unescape(&key), String::new()));
    };
    // Skip separator run: whitespace, then one optional =/:, then whitespace.
    let mut k = sep;
    while k < bytes.len() && (bytes[k] == ' ' || bytes[k] == '\t' || bytes[k] == '\u{000C}') {
        k += 1;
    }
    if k < bytes.len() && (bytes[k] == '=' || bytes[k] == ':') {
        k += 1;
    }
    while k < bytes.len() && (bytes[k] == ' ' || bytes[k] == '\t' || bytes[k] == '\u{000C}') {
        k += 1;
    }
    let value: String = bytes[k..].iter().collect();
    if key.is_empty() {
        return None;
    }
    Some((unescape(&key), unescape(&value)))
}

pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('u') => {
                let mut code = String::new();
                for _ in 0..4 {
                    if let Some(h) = chars.next() {
                        code.push(h);
                    }
                }
                if let Ok(n) = u32::from_str_radix(&code, 16) {
                    if let Some(ch) = char::from_u32(n) {
                        out.push(ch);
                        continue;
                    }
                }
                let _ = write!(out, "\\u{code}");
            }
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{000C}'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
