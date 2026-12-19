// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.ecma` (9 Java files; see file
//! map). Provides ECMAScript number-to-string
//! (`EcmaNumberToString`, over port primitives), primitive
//! conversions, `ObjectType`/`ArrayType`/`EcmaType` (6e-108).

pub mod array_type;
pub mod ecma_script;
pub mod ecma_script_parse;
pub mod ecma_script_uri;
pub mod ecma_type;
pub mod not_compile_time;
pub mod number_to_string;
pub mod object_type;

use crate::flash::EcmaValue;

pub use self::ecma_type::EcmaType;

/// ECMAScript `Number::toString` for a double (radix 10):
/// Java `EcmaScript.toString(Object)` number arm
/// (EcmaScript.java:585-619) — the `(int)dn == dn`
/// shortcut first, then infinities/NaN, then
/// `EcmaNumberToString.stringFor` (faithful port in
/// `number_to_string`, landed FLEX-229).
#[must_use]
pub fn number_to_string(value: f64) -> String {
    let dn = value;
    // Java `(int) dn` saturates (NaN -> 0); Rust `as i32`
    // saturates identically.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (int) narrowing cast replicated"
    )]
    let as_int = dn as i32;
    #[expect(
        clippy::float_cmp,
        reason = "Java `(int) dn == dn` exact comparison replicated (EcmaScript.java:595)"
    )]
    if f64::from(as_int) == dn {
        return as_int.to_string();
    }
    if dn == f64::INFINITY {
        return "Infinity".to_string();
    }
    if dn == f64::NEG_INFINITY {
        return "-Infinity".to_string();
    }
    if dn.is_nan() {
        return "NaN".to_string();
    }
    self::number_to_string::string_for(dn)
}

/// JavaScript truthiness (Java `EcmaScript.toBoolean`).
#[must_use]
pub fn to_boolean(value: &EcmaValue) -> bool {
    match value {
        EcmaValue::Bool(b) => *b,
        EcmaValue::Number(n) => *n != 0.0 && !n.is_nan(),
        EcmaValue::Str(s) => !s.is_empty(),
        EcmaValue::Null | EcmaValue::Undefined => false,
        EcmaValue::Object(_)
        | EcmaValue::Array(_)
        | EcmaValue::NotCompileTime(_)
        | EcmaValue::Decimal(_)
        | EcmaValue::Float4(_) => true,
    }
}

/// Java `EcmaScript.type` (EcmaScript.java:186-218):
/// `None` (Java `null`) is `NULL`; the port's f64-only
/// number domain has no `FLOAT` results (Float4 rides
/// its own variant, FLEX-229 slice 3a).
#[must_use]
pub fn ecma_type_of(value: Option<&EcmaValue>) -> EcmaType {
    match value {
        None | Some(EcmaValue::Null) => EcmaType::Null,
        Some(EcmaValue::Undefined) => EcmaType::Undefined,
        Some(EcmaValue::Str(_)) => EcmaType::Str,
        Some(EcmaValue::Number(_)) => EcmaType::Number,
        Some(EcmaValue::Bool(_)) => EcmaType::Boolean,
        // Java EcmaScript.type: NotCompileTime/Decimal128
        // classes are unmatched, so they fall to OBJECT.
        Some(
            EcmaValue::Object(_)
            | EcmaValue::Array(_)
            | EcmaValue::NotCompileTime(_)
            | EcmaValue::Decimal(_),
        ) => EcmaType::Object,
        Some(EcmaValue::Float4(_)) => EcmaType::Float4,
    }
}

/// AS2 number conversion (`EcmaScript.toNumberAs2`,
/// EcmaScript.java:169-176): null and the empty string
/// are NaN, everything else delegates to `toNumber`.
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
        EcmaValue::Object(_)
        | EcmaValue::Array(_)
        | EcmaValue::NotCompileTime(_)
        | EcmaValue::Decimal(_)
        | EcmaValue::Float4(_) => 0.0,
    }
}

/// ECMAScript abstract equality (`EcmaScript.equals`) over
/// the port's primitive domain (`EcmaValue` has no object
/// variants; Java object/array cases land with the ecma
/// ObjectType port).
#[must_use]
#[expect(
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
#[expect(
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
