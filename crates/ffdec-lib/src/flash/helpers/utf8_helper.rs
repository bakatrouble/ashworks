// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.helpers.utf8.Utf8Helper`
//! (`helpers/utf8/Utf8Helper.java`): the byte-level
//! UTF-8 decode that renders invalid bytes as
//! `{invalid_utf8=N}` marker text (`decode`,
//! :162-222; `escapeInvalidUtf8Char`, :157-160),
//! its inverse `getBytes` (:115-139) and
//! `stripEscapes` (:110-113).
//!
//! Documented deviation: Java finishes `decode`
//! with `new String(bytes, UTF-8)`, whose decoder
//! replaces still-malformed sequences (overlong
//! forms, surrogate halves — the manual scan only
//! checks continuation-byte shape) with U+FFFD;
//! the port finishes with `String::from_utf8_lossy`,
//! the same replacement stance.

/// Marker text for one invalid byte (Java
/// `escapeInvalidUtf8Char`, Utf8Helper.java:157-160).
fn escape_invalid_utf8_char(v: u8, out: &mut Vec<u8>) {
    out.extend_from_slice(b"{invalid_utf8=");
    out.extend_from_slice(v.to_string().as_bytes());
    out.push(b'}');
}

/// Decodes bytes the Java way (Java `decode`,
/// Utf8Helper.java:162-222): structurally valid
/// UTF-8 sequences pass through; every invalid
/// byte becomes `{invalid_utf8=N}` text.
#[must_use]
pub fn utf8_decode(data: &[u8]) -> String {
    let mut baos: Vec<u8> = Vec::with_capacity(data.len());
    let length = data.len();
    let mut i = 0_usize;
    while i < length {
        let v = data[i];
        let mut num_next_bytes: usize = 0;
        if v & 0x80 == 0 {
            baos.push(v);
        } else if v & 0xC0 == 0x80 {
            escape_invalid_utf8_char(v, &mut baos);
        } else if v & 0xE0 == 0xC0 {
            num_next_bytes = 1;
        } else if v & 0xF0 == 0xE0 {
            num_next_bytes = 2;
        } else if v & 0xF8 == 0xF0 {
            num_next_bytes = 3;
        } else {
            escape_invalid_utf8_char(v, &mut baos);
        }
        if num_next_bytes > 0 {
            if i + num_next_bytes >= length {
                escape_invalid_utf8_char(v, &mut baos);
                i += 1;
                continue;
            }
            let mut valid_next_bytes = true;
            // Java truncates the count at an ASCII byte
            // (Utf8Helper.java:195-197); tracked apart
            // from the loop bound here.
            let mut escape_count = num_next_bytes;
            for j in 0..num_next_bytes {
                let v2 = data[i + 1 + j];
                if v2 & 0xC0 != 0x80 {
                    if v2 & 0x80 == 0 {
                        escape_count = j;
                    }
                    valid_next_bytes = false;
                    break;
                }
            }
            if valid_next_bytes {
                baos.push(v);
                for j in 0..num_next_bytes {
                    baos.push(data[i + 1 + j]);
                }
            } else {
                escape_invalid_utf8_char(v, &mut baos);
                for j in 0..escape_count {
                    escape_invalid_utf8_char(data[i + 1 + j], &mut baos);
                }
                num_next_bytes = escape_count;
            }
            i += num_next_bytes;
        }
        i += 1;
    }
    String::from_utf8_lossy(&baos).into_owned()
}

/// Finds the next `{invalid_utf8<sep>N}` marker at
/// or after `start` (Java `INVALID_UTF8_PATTERN`,
/// Utf8Helper.java:53): returns byte range and value.
fn find_invalid_marker(bytes: &[u8], start: usize) -> Option<(usize, usize, u32)> {
    let needle: &[u8] = b"{invalid_utf8";
    let mut i = start;
    while i + needle.len() + 2 <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let sep = bytes[i + needle.len()];
            if sep == b'=' || sep == b':' {
                let mut j = i + needle.len() + 1;
                let mut value: u32 = 0;
                let mut digits = 0_usize;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    value = value * 10 + u32::from(bytes[j] - b'0');
                    j += 1;
                    digits += 1;
                }
                if digits > 0 && j < bytes.len() && bytes[j] == b'}' {
                    return Some((i, j + 1, value));
                }
            }
        }
        i += 1;
    }
    None
}

/// Encodes text back to bytes (Java `getBytes`,
/// Utf8Helper.java:115-139): each
/// `{invalid_utf8=N}` marker becomes byte `N`.
#[must_use]
pub fn utf8_get_bytes(text: &str) -> Vec<u8> {
    if !text.contains("invalid_utf8") {
        return text.as_bytes().to_vec();
    }
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut start = 0_usize;
    let mut search_from = 0_usize;
    while let Some((marker_start, marker_end, value)) = find_invalid_marker(bytes, search_from) {
        out.extend_from_slice(&bytes[start..marker_start]);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java ByteArrayOutputStream.write(int) keeps the low byte"
        )]
        out.push(value as u8);
        start = marker_end;
        search_from = marker_end;
    }
    out.extend_from_slice(&bytes[start..]);
    out
}

/// Strips invalid-byte markers and unescapes
/// `{+invalid_utf8=N}` literals (Java
/// `stripEscapes`, Utf8Helper.java:110-113).
#[must_use]
pub fn utf8_strip_escapes(text: &str) -> String {
    // Java: replace {invalid_utf8=NNN} with "",
    // then {+(+*invalid_utf8=NNN)} with {$1}.
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0_usize;
    while i < bytes.len() {
        if let Some((s, e, _)) = find_invalid_marker(bytes, i)
            && s == i
            && bytes.get(i + "{invalid_utf8".len()) == Some(&b'=')
        {
            i = e;
            continue;
        }
        if bytes[i] == b'{'
            && let Some(inner) = match_plus_marker(bytes, i)
        {
            out.push(b'{');
            out.extend_from_slice(inner);
            i += 1 + inner.len() + 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Matches `{+...+invalid_utf8=NNN}` at `start`
/// (Java `\{\+(\+*invalid_utf8=[0-9]+)\}`):
/// returns the inner text after the leading `+`s.
fn match_plus_marker(bytes: &[u8], start: usize) -> Option<&[u8]> {
    if bytes.get(start + 1) != Some(&b'+') {
        return None;
    }
    // Java `\{\+(\+*invalid_utf8=...)\}`: the capture
    // starts right after the first `+` and keeps any
    // extra pluses.
    let inner_start = start + 2;
    let mut i = inner_start;
    while bytes.get(i) == Some(&b'+') {
        i += 1;
    }
    let needle: &[u8] = b"invalid_utf8=";
    if bytes.get(i..i + needle.len()) != Some(needle) {
        return None;
    }
    i += needle.len();
    let mut digits = 0_usize;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
        digits += 1;
    }
    if digits == 0 || bytes.get(i) != Some(&b'}') {
        return None;
    }
    Some(&bytes[inner_start..i])
}
