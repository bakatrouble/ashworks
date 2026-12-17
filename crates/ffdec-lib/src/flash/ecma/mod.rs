// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.ecma` (9 Java files; see file
//! map). Provides ECMAScript number-to-string
//! (`EcmaNumberToString`, over port primitives), primitive
//! conversions, `ObjectType`/`ArrayType`/`EcmaType` (6e-108).

pub mod array_type;
pub mod ecma_type;
pub mod object_type;

use crate::flash::EcmaValue;

pub use self::ecma_type::EcmaType;

/// ECMAScript `Number::toString` for a double (radix 10).
///
/// Port of the algorithm in FFDec's `EcmaScript.toString(double)`
/// (used via `EcmaNumberToString`): integral values print without a
/// fraction, others use the shortest round-trip decimal (Rust's
/// `{}` formatting for `f64` matches Java `Double.toString` on the
/// values that reach this path; exponent form differs and is
/// normalized in the ecma slice).
#[must_use]
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let s = format!("{value}");
    s
}

/// AS2 number conversion (`EcmaScript.toNumberAs2`):
/// null and the empty string are NaN, everything else
/// delegates to the port number conversion.
#[must_use]
/// JavaScript truthiness (Java `EcmaScript.toBoolean`).
pub fn to_boolean(value: &EcmaValue) -> bool {
    match value {
        EcmaValue::Bool(b) => *b,
        EcmaValue::Number(n) => *n != 0.0 && !n.is_nan(),
        EcmaValue::Str(s) => !s.is_empty(),
        EcmaValue::Null | EcmaValue::Undefined => false,
        EcmaValue::Object(_) | EcmaValue::Array(_) => true,
    }
}

/// Java `EcmaScript.type` (EcmaScript.java:186-218):
/// `None` (Java `null`) is `NULL`; the port's f64-only
/// number domain has no `FLOAT`/`FLOAT4` results.
#[must_use]
pub fn ecma_type_of(value: Option<&EcmaValue>) -> EcmaType {
    match value {
        None | Some(EcmaValue::Null) => EcmaType::Null,
        Some(EcmaValue::Undefined) => EcmaType::Undefined,
        Some(EcmaValue::Str(_)) => EcmaType::Str,
        Some(EcmaValue::Number(_)) => EcmaType::Number,
        Some(EcmaValue::Bool(_)) => EcmaType::Boolean,
        Some(EcmaValue::Object(_) | EcmaValue::Array(_)) => EcmaType::Object,
    }
}

#[must_use]
pub fn to_number_as2(value: &EcmaValue) -> f64 {
    match value {
        EcmaValue::Null => f64::NAN,
        EcmaValue::Str(text) if text.is_empty() => f64::NAN,
        _ => value.to_number(),
    }
}

/// AS2 float-point conversion (`Action.toFloatPoint`)
/// over the port domain: numbers pass through,
/// null/undefined are NaN, booleans are 1/0, strings
/// parse or are NaN (Java returns 0 for other types,
/// which the port domain has no variants for).
#[must_use]
pub fn to_float_point(value: &EcmaValue) -> f64 {
    match value {
        EcmaValue::Number(number) => *number,
        EcmaValue::Null | EcmaValue::Undefined => f64::NAN,
        EcmaValue::Bool(flag) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        EcmaValue::Str(text) => text.trim().parse::<f64>().unwrap_or(f64::NAN),
        EcmaValue::Object(_) | EcmaValue::Array(_) => 0.0,
    }
}

/// ECMAScript abstract equality (`EcmaScript.equals`) over
/// the port's primitive domain (`EcmaValue` has no object
/// variants; Java object/array cases land with the ecma
/// ObjectType port).
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "ECMAScript abstract equality compares numbers by exact value"
)]
pub fn ecma_equals(left: &EcmaValue, right: &EcmaValue) -> bool {
    use EcmaValue::{Bool, Null, Number, Str, Undefined};
    match (left, right) {
        (Bool(_), _) => ecma_equals(&Number(left.to_number()), right),
        (_, Bool(_)) => ecma_equals(left, &Number(right.to_number())),
        (Null, Undefined) | (Undefined, Null) => true,
        (Number(left_num), Number(right_num)) => left_num == right_num,
        (Str(left_str), Str(right_str)) => left_str == right_str,
        (Number(num), Str(_)) | (Str(_), Number(num)) => {
            // Mixed number/string: compare numerically.
            let other = if matches!(left, Number(_)) {
                right
            } else {
                left
            };
            *num == other.to_number()
        }
        _ => left == right,
    }
}

/// ECMAScript strict equality (`EcmaScript.strictEquals`)
/// over the port's primitive domain: same type and
/// value (NaN unequal, +0/-0 equal, matching Java
/// double comparison in the port's `EcmaValue`).
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "ECMAScript strict equality compares numbers by exact value"
)]
pub fn ecma_strict_equals(left: &EcmaValue, right: &EcmaValue) -> bool {
    match (left, right) {
        (EcmaValue::Number(left_num), EcmaValue::Number(right_num)) => left_num == right_num,
        _ => left == right,
    }
}

/// ECMAScript relational compare (`EcmaScript.compare`):
/// `-1`/`0`/`1`, or `None` for Java's `Undefined` result
/// (NaN involved). String pairs compare by UTF-16 code
/// units, as Java `String.compareTo`.
#[must_use]
pub fn ecma_compare(left: &EcmaValue, right: &EcmaValue) -> Option<i32> {
    if let (EcmaValue::Str(left_str), EcmaValue::Str(right_str)) = (left, right) {
        let left_units: Vec<u16> = left_str.encode_utf16().collect();
        let right_units: Vec<u16> = right_str.encode_utf16().collect();
        return Some(match left_units.cmp(&right_units) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        });
    }
    let left_num = left.to_number();
    let right_num = right.to_number();
    if left_num.is_nan() || right_num.is_nan() {
        return None;
    }
    Some(match left_num.partial_cmp(&right_num) {
        Some(std::cmp::Ordering::Less) => -1,
        Some(std::cmp::Ordering::Equal) => 0,
        _ => 1,
    })
}
