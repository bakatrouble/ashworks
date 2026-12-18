// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `Double.parseDouble` helpers (split
//! from `ecma_script` for the layout gate;
//! FLEX-265): `java_trim`, `java_parse_double`
//! and its grammar helpers (EcmaScript.java
//! `Double.valueOf` call sites).

/// Java `String.trim()` (chars <= U+0020 removed from both
/// ends; `Double.parseDouble` applies it before parsing).
fn java_trim(input: &str) -> &str {
    // FLEX-265: byte fast path — chars <= U+0020 are
    // all single-byte ASCII, so byte-wise trimming
    // is identical to the char predicate; the common
    // no-trim case returns the input untouched
    // (the predicate searcher dominated idx372
    // flag-on time at tens of millions of calls).
    let bytes = input.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && bytes[start] <= b' ' {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && bytes[end - 1] <= b' ' {
        end -= 1;
    }
    if start == 0 && end == bytes.len() {
        return input;
    }
    &input[start..end]
}

/// Java `Double.parseDouble`/`Double.valueOf` (JLS
/// floating-point literal grammar): trims, then accepts
/// `NaN`, `Infinity`, hex floats (binary exponent
/// mandatory) and decimal forms with an optional
/// `f`/`F`/`d`/`D` suffix. Anything else is NaN (the
/// port-domain stand-in for the caught
/// `NumberFormatException` at the `EcmaScript` call
/// sites). Hex mantissas beyond f64 precision accumulate
/// in f64 arithmetic (documented approximation; SWF
/// constants do not carry such strings).
#[must_use]
pub fn java_parse_double(input: &str) -> f64 {
    let trimmed = java_trim(input);
    if trimmed.is_empty() {
        return f64::NAN;
    }
    let (sign, rest) = match trimmed.strip_prefix('-') {
        Some(stripped) => (-1.0, stripped),
        None => match trimmed.strip_prefix('+') {
            Some(stripped) => (1.0, stripped),
            None => (1.0, trimmed),
        },
    };
    if rest == "NaN" {
        return f64::NAN;
    }
    if rest == "Infinity" {
        return sign * f64::INFINITY;
    }
    if rest.starts_with("0x") || rest.starts_with("0X") {
        return sign * parse_hex_float(&rest[2..]);
    }
    // Decimal: optional type suffix, then strict grammar
    // validation before delegating to Rust's parser (so
    // Rust-only forms like "inf" never leak through).
    let digits = if matches!(rest.chars().last(), Some('f' | 'F' | 'd' | 'D')) {
        &rest[..rest.len() - 1]
    } else {
        rest
    };
    if !is_decimal_literal(digits) {
        return f64::NAN;
    }
    sign * digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// JLS decimal literal shape (after sign/suffix removal):
/// `Digits [. Digits] [exp]`, `. Digits [exp]`, or
/// `Digits . [exp]`, where exp is `[eE] [+-] Digits`.
fn is_decimal_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut int_digits = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        int_digits += 1;
    }
    let mut frac_digits = 0usize;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            frac_digits += 1;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return false;
        }
    }
    i == bytes.len()
}

/// Hex float body after `0x`: hex digits with optional
/// fraction; the binary exponent (`p`/`P`) is mandatory
/// in `Double.parseDouble` (JLS). NaN on any malformed
/// input.
fn parse_hex_float(body: &str) -> f64 {
    let Some(p_pos) = body.find(['p', 'P']) else {
        return f64::NAN;
    };
    let mantissa_text = &body[..p_pos];
    let exponent_text = &body[p_pos + 1..];
    let Ok(exponent) = exponent_text.parse::<i32>() else {
        return f64::NAN;
    };
    let (int_text, frac_text) = match mantissa_text.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (mantissa_text, ""),
    };
    if int_text.is_empty() && frac_text.is_empty() {
        return f64::NAN;
    }
    if !int_text.bytes().all(|b| b.is_ascii_hexdigit())
        || !frac_text.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return f64::NAN;
    }
    // Accumulate significand in f64 (see module doc).
    let mut value = 0.0f64;
    for digit in int_text.bytes() {
        value = value * 16.0 + f64::from(char::from(digit).to_digit(16).unwrap_or(0));
    }
    let mut scale = 1.0f64;
    for digit in frac_text.bytes() {
        scale /= 16.0;
        value += f64::from(char::from(digit).to_digit(16).unwrap_or(0)) * scale;
    }
    value * f64::powi(2.0, exponent)
}
