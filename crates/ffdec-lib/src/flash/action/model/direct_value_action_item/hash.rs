// SPDX-License-Identifier: LGPL-3.0-or-later
//! Push-value conversion/hash helpers for
//! `DirectValueActionItem` (split for the <400-line
//! layout limit; mapping in `direct_value_action_item`).

use crate::flash::EcmaValue;
use crate::flash::action::swf4::push::PushValue;

/// Converts a push value to the port ECMA domain (Java
/// `getResult()` arms; register/constant handled by
/// callers before this is reached for those variants).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "Java getResult widens the long to double the same way"
)]
pub fn push_value_to_ecma(value: &PushValue) -> EcmaValue {
    match value {
        PushValue::Str(text) => EcmaValue::Str(text.clone()),
        PushValue::Float(number) => EcmaValue::Number(f64::from(*number)),
        PushValue::Null => EcmaValue::Null,
        PushValue::Undefined | PushValue::Register(_) | PushValue::Constant(_) => {
            EcmaValue::Undefined
        }
        PushValue::Bool(flag) => EcmaValue::Bool(*flag),
        PushValue::Double(number) => EcmaValue::Number(*number),
        PushValue::Int(number) => EcmaValue::Number(*number as f64),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Java getResult widens the long to double the same way"
)]
pub(super) fn push_value_to_number(value: &PushValue) -> f64 {
    match value {
        PushValue::Str(text) => text.trim().parse::<f64>().unwrap_or(f64::NAN),
        PushValue::Float(number) => f64::from(*number),
        PushValue::Double(number) => *number,
        PushValue::Int(number) => *number as f64,
        PushValue::Bool(true) => 1.0,
        _ => f64::NAN,
    }
}

/// Java `Objects.hashCode(value)` for the push-value
/// domain (identity-hash cases documented in the
/// module doc).
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java hashCode folds 64-bit hashes into int the same way"
)]
pub(super) fn java_value_hash(value: &PushValue) -> i32 {
    match value {
        PushValue::Str(text) => {
            // Java String.hashCode over UTF-16 units.
            let mut hash: i32 = 0;
            for unit in text.encode_utf16() {
                hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
            }
            hash
        }
        PushValue::Float(number) => number.to_bits().cast_signed(),
        PushValue::Null | PushValue::Undefined | PushValue::Constant(_) => 0,
        PushValue::Register(register) => 47 * 3 + register.number,
        PushValue::Bool(flag) => {
            if *flag {
                1231
            } else {
                1237
            }
        }
        PushValue::Double(number) => {
            let bits = number.to_bits();
            ((bits >> 32) ^ bits) as i32
        }
        PushValue::Int(number) => (*number ^ (*number >> 32)) as i32,
    }
}

/// `^level_[0-9]+$` port (Java `String.matches`).
pub(super) fn is_level_name(name: &str) -> bool {
    match name.strip_prefix("level_") {
        Some(digits) => !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}
