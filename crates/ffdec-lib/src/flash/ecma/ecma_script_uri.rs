// SPDX-License-Identifier: LGPL-3.0-or-later
//! URI encode/decode family of
//! `com.jpexs.decompiler.flash.ecma.EcmaScript`
//! (EcmaScript.java:738-866), split from `ecma_script`
//! for the <400-line layout gate. Upstream quirks are
//! preserved verbatim and cited: `customDecode` never
//! writes non-`%` characters to its output buffer, and
//! its multibyte branch is unreachable because the
//! leading-bit test shifts a two-hex-digit value by 15.

use crate::flash::EcmaValue;

/// Java `toHex` (EcmaScript.java:738-740): hex digit for
/// values < 10 uppercase-letters beyond; the Java `(char)`
/// cast truncates to 16 bits.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java (char) cast truncation replicated (ch is a UTF-16 unit quotient/remainder)"
)]
fn to_hex(ch: i32) -> char {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (char) cast truncation replicated"
    )]
    let value = if ch < 10 {
        i32::from(b'0') + ch
    } else {
        i32::from(b'A') + ch - 10
    };
    char::from_u32(u32::from(value as u16)).unwrap_or('\u{fffd}')
}

/// Java `customEncode` (:758-770): iterates UTF-16 code
/// units (`String.toCharArray`); units outside the valid
/// set become `%XY` (with the `toHex` overflow quirk for
/// units > 255).
fn custom_encode(input: &str, valid_chars: &str) -> String {
    let valid: Vec<u16> = valid_chars.encode_utf16().collect();
    let mut result = String::new();
    for ch in input.encode_utf16() {
        if valid.contains(&ch) {
            result.push(char::from_u32(u32::from(ch)).unwrap_or('\u{fffd}'));
        } else {
            result.push('%');
            result.push(to_hex(i32::from(ch) / 16));
            result.push(to_hex(i32::from(ch) % 16));
        }
    }
    result
}

/// Java `customDecode` (:772-816): only `%`-escapes are
/// decoded into the output buffer (plain characters are
/// dropped — upstream behavior, preserved). Reserved
/// decoded chars are re-emitted as their original
/// `%XX` UTF-8 bytes. The `msb` multibyte loop is dead
/// upstream (two hex digits shift to 0) and kept as
/// written. Buffer bytes decode as UTF-8 with U+FFFD
/// replacement (Java `String(bytes, "UTF-8")`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java ByteArrayOutputStream.write(int) low-byte semantics (values are two-hex-digit parses, 0..=255)"
)]
fn custom_decode(input: &str, reserved_set: &str) -> String {
    let units: Vec<u16> = input.encode_utf16().collect();
    let reserved: Vec<u16> = reserved_set.encode_utf16().collect();
    let mut bytes: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < units.len() {
        let ch = units[i];
        if ch == u16::from(b'%') && i + 2 < units.len() {
            let mut k = i;
            // Java Integer.parseInt(input.substring(k+1, k+3), 16);
            // NumberFormatException is caught (nothing written).
            if let Ok(b) = parse_hex_pair(&units, k + 1) {
                let mut b_value = b;
                let mut msb = (b_value >> 15) & 1;
                if msb == 0 {
                    let c = b_value as u16;
                    if reserved.contains(&c) {
                        // Utf8Helper.getBytes(input.substring(k, k+3))
                        let original: String = units[k..k + 3]
                            .iter()
                            .map(|&unit| char::from_u32(u32::from(unit)).unwrap_or('\u{fffd}'))
                            .collect();
                        bytes.extend_from_slice(original.as_bytes());
                    } else {
                        bytes.push(b_value as u8);
                    }
                } else {
                    // Dead branch upstream (see module doc);
                    // kept as written with bounds-safe reads.
                    while msb == 1 && k < units.len() && units[k] == u16::from(b'%') {
                        match parse_hex_pair(&units, k + 1) {
                            Ok(parsed) => b_value = parsed,
                            Err(()) => break,
                        }
                        msb = (b_value >> 15) & 1;
                        bytes.push(b_value as u8);
                        k += 3;
                    }
                }
            }
        }
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Java `Integer.parseInt(two UTF-16 units, 16)`; `Err`
/// stands in for the caught `NumberFormatException`.
fn parse_hex_pair(units: &[u16], start: usize) -> Result<i32, ()> {
    let pair = units.get(start..start + 2).ok_or(())?;
    let text: String = pair
        .iter()
        .map(|&unit| char::from_u32(u32::from(unit)).unwrap_or('\u{fffd}'))
        .collect();
    // Java parseInt also accepts a leading sign; two-char
    // inputs here are hex digits or they fail.
    i32::from_str_radix(&text, 16).map_err(|_| ())
}

/// Java `simpleCustomEncode` (:742-748).
fn simple_custom_encode(input: &str, additional_valid_chars: &str) -> String {
    let mut valid = String::from("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789");
    valid.push_str(additional_valid_chars);
    custom_encode(input, &valid)
}

/// Java `simpleCustomDecode` (:750-756).
fn simple_custom_decode(input: &str, additional_valid_chars: &str) -> String {
    let mut valid = String::from("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789");
    valid.push_str(additional_valid_chars);
    custom_decode(input, &valid)
}

/// Java `EcmaScript.encodeUriComponent` (:818-820).
#[must_use]
pub fn encode_uri_component(value: &EcmaValue) -> String {
    simple_custom_encode(&value.to_string_value(), "-_.!~*'()")
}

/// Java `EcmaScript.encodeUri` (:827-829).
#[must_use]
pub fn encode_uri(value: &EcmaValue) -> String {
    simple_custom_encode(&value.to_string_value(), ";/?:@&=+$,#-_.!~*'()")
}

/// Java `EcmaScript.escape` (:836-838).
#[must_use]
pub fn escape(value: &EcmaValue) -> String {
    simple_custom_encode(&value.to_string_value(), "@-_.*+/")
}

/// Java `EcmaScript.decodeUriComponent` (:845-847).
#[must_use]
pub fn decode_uri_component(value: &EcmaValue) -> String {
    simple_custom_decode(&value.to_string_value(), "-_.!~*'()")
}

/// Java `EcmaScript.decodeUri` (:854-856).
#[must_use]
pub fn decode_uri(value: &EcmaValue) -> String {
    simple_custom_decode(&value.to_string_value(), ";/?:@&=+$,#-_.!~*'()")
}

/// Java `EcmaScript.unescape` (:863-865).
#[must_use]
pub fn unescape(value: &EcmaValue) -> String {
    simple_custom_decode(&value.to_string_value(), "@-_.*+/")
}
