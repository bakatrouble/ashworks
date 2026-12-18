// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.ecma.EcmaScript`
//! (866 lines; the URI encode/decode family lives in
//! `ecma_script_uri` for the <400-line layout gate).
//! Conversions already ported in `flash::ecma` /
//! `EcmaValue` (toBoolean, type, abstract equality,
//! relational compare) stay there; this file carries the
//! remaining runtime semantics: Java `Double.valueOf`
//! string parsing, `toNumber`/`toPrimitive` object arms,
//! `toUint32`, `parseFloat`/`parseInt`/`isNaN`/`isFinite`
//! and `typeString` (EcmaScript.java:40-117, :225-267,
//! :552-583, :636-736). Upstream quirks are preserved
//! verbatim and cited (see `parse_int`).

use crate::flash::EcmaValue;
use crate::graph::model::callable::Callable;

use super::ecma_type_of;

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

/// Java `EcmaScript.toNumber` (EcmaScript.java:40-85)
/// over the port domain. The string arm is the Java
/// `Double.valueOf` grammar (`java_parse_double`), with
/// the upstream empty-string special case returning 0.
#[must_use]
pub fn to_number(value: &EcmaValue) -> f64 {
    match value {
        // Undefined; NotCompileTime/Decimal128 via
        // toPrimitive's else-branch (Undefined); Float4 via
        // the explicit Java arm. All -> NaN.
        EcmaValue::Undefined
        | EcmaValue::NotCompileTime(_)
        | EcmaValue::Decimal(_)
        | EcmaValue::Float4(_) => f64::NAN,
        EcmaValue::Null | EcmaValue::Bool(false) => 0.0,
        EcmaValue::Bool(true) => 1.0,
        EcmaValue::Number(number) => *number,
        EcmaValue::Str(text) => {
            if text.is_empty() {
                0.0
            } else {
                java_parse_double(text)
            }
        }
        EcmaValue::Object(_) | EcmaValue::Array(_) => to_number(&to_primitive(value, "Number")),
    }
}

/// Java `EcmaScript.toPrimitive` (EcmaScript.java:91-117):
/// primitives pass through; objects go through
/// `object_defaultValue` with the given hint.
#[must_use]
pub fn to_primitive(value: &EcmaValue, preferred_type: &str) -> EcmaValue {
    match value {
        EcmaValue::Object(_) | EcmaValue::Array(_) => object_default_value(value, preferred_type),
        // Java toPrimitive else-branch (NotCompileTime/
        // Decimal128/Float4 are not ObjectTypes):
        // Undefined.INSTANCE.
        EcmaValue::NotCompileTime(_) | EcmaValue::Decimal(_) | EcmaValue::Float4(_) => {
            EcmaValue::Undefined
        }
        other => other.clone(),
    }
}

/// Java `EcmaScript.object_defaultValue(ObjectType, String)`
/// (EcmaScript.java:150-167): `"String"` calls `toString`,
/// `"Number"` calls `valueOf`, anything else is the
/// object's own `toPrimitive()` (= `toString()` upstream).
#[must_use]
pub fn object_default_value(value: &EcmaValue, hint: &str) -> EcmaValue {
    match value {
        EcmaValue::Object(object) => match hint {
            "String" => object
                .call_named("toString", &[])
                .unwrap_or(EcmaValue::Undefined),
            "Number" => object
                .call_named("valueOf", &[])
                .unwrap_or(EcmaValue::Undefined),
            _ => EcmaValue::Str(object.display_string().to_string()),
        },
        EcmaValue::Array(array) => match hint {
            "String" => array
                .call_named("toString", &[])
                .unwrap_or(EcmaValue::Undefined),
            "Number" => array
                .call_named("valueOf", &[])
                .unwrap_or(EcmaValue::Undefined),
            _ => EcmaValue::Str(array.display_string()),
        },
        other => other.clone(),
    }
}

/// Java `EcmaScript.object_get`/`object_getProperty`
/// (:119-137): attribute lookup on object/array values;
/// non-objects yield `Undefined` (the Java signature
/// only receives `ObjectType`).
#[must_use]
pub fn object_get(value: &EcmaValue, property: &str) -> EcmaValue {
    match value {
        EcmaValue::Object(object) => object.get_attribute(property),
        EcmaValue::Array(array) => array.get_attribute(property),
        _ => EcmaValue::Undefined,
    }
}

/// Java `EcmaScript.toUint32` (:561-581): NaN/±0/Infinity
/// map to 0; otherwise truncate toward zero and mask to
/// 32 bits (Java `(long)` cast saturates first).
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java (long) saturation then 32-bit mask, as written"
)]
pub fn to_uint32(value: &EcmaValue) -> u32 {
    let n = to_number(value);
    if n.is_nan() || n == 0.0 || n.is_infinite() {
        return 0;
    }
    let pos_int = (n.signum() * n.abs().floor()) as i64;
    (pos_int & 0xffff_ffff) as u32
}

/// Java `EcmaScript.toInt32` (:552-554).
#[must_use]
#[allow(
    clippy::cast_possible_wrap,
    reason = "Java (int) narrowing of the uint32 result, as written"
)]
pub fn to_int32(value: &EcmaValue) -> i32 {
    to_uint32(value) as i32
}

/// Java `EcmaScript.typeString` (:225-267). The port
/// domain has no FLOAT/FLOAT4 results, so those arms
/// collapse into the `object` default as upstream.
#[must_use]
pub fn type_string(value: Option<&EcmaValue>) -> &'static str {
    match ecma_type_of(value) {
        super::EcmaType::Str => "string",
        super::EcmaType::Boolean => "boolean",
        super::EcmaType::Number => "number",
        super::EcmaType::Undefined => "undefined",
        // NULL is "object" in AS3 (upstream comment).
        super::EcmaType::Null | super::EcmaType::Object => "object",
        super::EcmaType::Float => "float",
        super::EcmaType::Float4 => "float4",
    }
}

/// Java `EcmaScript.parseFloat` (:636-658): skip leading
/// `Character.isWhitespace`, then `Double.parseDouble`
/// the remainder (whole-string; junk suffixes are NaN —
/// unlike JS parseFloat). Port note: Rust
/// `char::is_whitespace` stands in for Java's set.
#[must_use]
pub fn parse_float(value: &EcmaValue) -> f64 {
    let input = value.to_string_value();
    let trimmed = input.trim_start_matches(char::is_whitespace);
    java_parse_double(trimmed)
}

/// Java `EcmaScript.isNaN` (:660-662).
#[must_use]
pub fn is_nan(value: &EcmaValue) -> bool {
    to_number(value).is_nan()
}

/// Java `EcmaScript.isFinite` (:669-671).
#[must_use]
pub fn is_finite(value: &EcmaValue) -> bool {
    to_number(value).is_finite()
}

/// Java `Long.parseLong(z, radix)` (FLEX-240): the
/// Java `NumberFormatException` propagates unchecked
/// out of `parseInt`; the Rust port returns the
/// `ParseIntError` and `parse_int` maps it to NaN (the
/// JS result), instead of panicking with the Java
/// message.
fn java_parse_long(text: &str, radix: u32) -> Result<i64, std::num::ParseIntError> {
    i64::from_str_radix(text, radix)
}

/// Java `allDigits` table (EcmaScript.java:723).
const ALL_DIGITS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Java `EcmaScript.parseInt` (:679-736), transliterated
/// including two upstream quirks, verified against the
/// Java method itself:
/// - the digit scan breaks at the FIRST character that
///   matches the allowed-digit regex (the negation is
///   missing upstream): a normal digit string yields
///   NaN (`z` becomes empty), junk prefixes end up in
///   `Long.parseLong` (Java throws `NumberFormatException`;
///   the port returns NaN, FLEX-240), and strings with
///   no allowed character pass through whole to
///   `Long.parseLong`;
/// - `Character.isWhitespace` skipping uses Rust's
///   `char::is_whitespace` set.
#[must_use]
#[allow(
    clippy::cognitive_complexity,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "faithful port of the Java parseInt (radix is range-checked 2..=36 before the casts; the returned long converts to f64 as in Java toNumber(long))"
)]
pub fn parse_int(value: &EcmaValue, radix: &EcmaValue) -> EcmaValue {
    let input = value.to_string_value();
    let s_original = input.trim_start_matches(char::is_whitespace);
    let mut s = s_original;
    let sign: i64 = if s.starts_with('-') { -1 } else { 1 };
    if s.starts_with('+') || s.starts_with('-') {
        s = &s[1..];
    }
    let mut r = to_int32(radix);
    let mut strip_prefix = true;
    if r != 0 {
        if !(2..=36).contains(&r) {
            return EcmaValue::Number(f64::NAN);
        }
        if r != 16 {
            strip_prefix = false;
        }
    } else {
        r = 10;
    }
    if strip_prefix
        && s.len() >= 2
        && s.get(..2)
            .is_some_and(|prefix| prefix.to_lowercase() == "0x")
    {
        s = &s[2..];
        r = 16;
    }
    let allowed_digits = &ALL_DIGITS[..r as usize];
    let mut z = s;
    for (i, ch) in s.chars().enumerate() {
        if allowed_digits.contains(ch) {
            if i == 0 {
                z = "";
                break;
            }
            z = &s[..byte_index_of_char(s, i)];
            break;
        }
    }
    if z.is_empty() {
        return EcmaValue::Number(f64::NAN);
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java returns sign * long; the port domain is f64"
    )]
    // FLEX-240: junk/overflow reaching parseLong is NaN
    // here (JS semantics), where Java throws.
    let Ok(number) = java_parse_long(z, u32::try_from(r).unwrap_or(0)) else {
        return EcmaValue::Number(f64::NAN);
    };
    EcmaValue::Number(sign as f64 * number as f64)
}

/// Byte index of the `char_index`-th char (Java indices
/// here are char-based; allowed digits are ASCII so the
/// prefix cut never splits a scalar in practice).
fn byte_index_of_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte_index, _)| byte_index)
}
