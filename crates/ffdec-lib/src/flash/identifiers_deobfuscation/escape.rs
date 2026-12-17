// SPDX-License-Identifier: LGPL-3.0-or-later
//! Paragraph escaping (Java `escapeOIdentifier`
//! :788/:833 and `unescapeOIdentifier` :880).
//! Iteration is over chars (Java iterates UTF-16
//! units; identical for the BMP text identifiers
//! carry).

use crate::flash::helpers::byte_to_hex;
use crate::flash::swf::Swf;

use super::limit_same_chars;

/// Escapes an obfuscated identifier (Java
/// `escapeOIdentifier(String)`, :833).
#[must_use]
pub fn escape_o_identifier(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut ret = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\n' => ret.push_str("\\n"),
            '\r' => ret.push_str("\\r"),
            '\t' => ret.push_str("\\t"),
            '\u{0008}' => ret.push_str("\\b"),
            '\u{000C}' => ret.push_str("\\f"),
            '\\' => ret.push_str("\\\\"),
            '\u{00A7}' => ret.push_str("\\\u{00A7}"),
            c if (c as u32) < 32 => {
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "Java (byte) cast of a <32 char (always fits)"
                )]
                let byte = c as u8;
                ret.push_str("\\x");
                ret.push_str(&byte_to_hex(byte));
            }
            c => {
                let mut num = 1;
                while i + num < chars.len() && chars[i + num] == c {
                    num += 1;
                }
                if i32::try_from(num).unwrap_or(i32::MAX) > limit_same_chars() {
                    ret.push_str("\\{");
                    ret.push_str(&num.to_string());
                    ret.push('}');
                    i += num - 1;
                }
                ret.push(c);
            }
        }
        i += 1;
    }
    ret
}

/// Unescapes a deobfuscated identifier (Java
/// `unescapeOIdentifier`, :880): SWF replacement
/// map reverse lookup first, then the
/// `§...§` paragraph form.
#[must_use]
pub fn unescape_o_identifier(swf: &Swf, text: &str) -> String {
    for (key, value) in swf.obfuscated_identifiers() {
        if value == text {
            return key;
        }
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return text.to_string();
    }
    if !(chars[0] == '\u{00A7}' && chars[chars.len() - 1] == '\u{00A7}') {
        return text.to_string();
    }
    let inner_end = chars.len() - 1;
    let mut ret = String::with_capacity(text.len());
    let mut i = 1;
    while i < inner_end {
        let mut c = chars[i];
        if c == '\\' {
            if i + 1 < inner_end {
                i += 1;
                c = chars[i];
                match c {
                    'n' => ret.push('\n'),
                    'r' => ret.push('\r'),
                    't' => ret.push('\t'),
                    'b' => ret.push('\u{0008}'),
                    'f' => ret.push('\u{000C}'),
                    '\\' => ret.push('\\'),
                    '\u{00A7}' => ret.push('\u{00A7}'),
                    'x' if i + 2 < inner_end => {
                        let hex: String = chars[i + 1..i + 3].iter().collect();
                        if let Ok(code) = u32::from_str_radix(&hex, 16)
                            && let Some(decoded) = char::from_u32(code)
                        {
                            ret.push(decoded);
                        }
                        i += 2;
                    }
                    '{' => {
                        if let Some(end_offset) =
                            chars[i..inner_end].iter().position(|&ch| ch == '}')
                        {
                            let end_pos = i + end_offset;
                            let num_text: String = chars[i + 1..end_pos].iter().collect();
                            if let Ok(num_repeat) = num_text.parse::<usize>() {
                                i = end_pos + 1;
                                if i < chars.len() {
                                    let repeated = chars[i];
                                    for _ in 0..num_repeat {
                                        ret.push(repeated);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else {
            ret.push(c);
        }
        i += 1;
    }
    ret
}
