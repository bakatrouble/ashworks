// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ValueKind` AS rendering and namespace-kind
//! classification (split of `trait_convert` for
//! the layout limit).

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

/// Value kinds that denote namespaces (Java
/// `ValueKind.isNamespace`).
#[must_use]
pub const fn is_namespace_value_kind(kind: u8) -> bool {
    matches!(kind, 0x08 | 0x17 | 0x18 | 0x19 | 0x1a | 0x05)
}

/// AS rendering of a constant (Java
/// `ValueKind.toString(ABC)`).
#[must_use]
pub fn value_kind_as_string(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    value_index: u32,
    kind: u8,
) -> String {
    let idx = i32::try_from(value_index).unwrap_or(0);
    match kind {
        0x03 => number_to_string(f64::from(pool.get_int(idx))),
        0x04 => number_to_string(f64::from(pool.get_uint(idx))),
        0x06 => number_to_string(pool.get_double(idx)),
        0x02 => {
            if abc.minor >= 17 {
                // Java ValueKind: getDecimal(..).toActionScriptString().
                pool.get_decimal128(idx).to_action_script_string()
            } else {
                let value = pool.get_float(idx);
                let mut text = number_to_string(f64::from(value));
                if value.is_finite() {
                    text.push('f');
                }
                text
            }
        }
        0x1e => {
            let values = pool.get_float4(idx);
            let mut text = String::from("float4(");
            for (position, value) in values.iter().enumerate() {
                if position > 0 {
                    text.push(',');
                }
                text.push_str(&number_to_string(f64::from(*value)));
                if value.is_finite() {
                    text.push('f');
                }
            }
            text.push(')');
            text
        }
        0x01 => format!("\"{}\"", escape_action_script_string(&pool.get_string(idx))),
        0x0b => String::from("true"),
        0x0a => String::from("false"),
        0x0c => String::from("null"),
        0x00 => String::from("undefined"),
        0x08 | 0x17 | 0x18 | 0x19 | 0x1a | 0x05 => {
            format!("\"{}\"", pool.namespace_name(idx).to_raw_string())
        }
        _ => String::from("?"),
    }
}
