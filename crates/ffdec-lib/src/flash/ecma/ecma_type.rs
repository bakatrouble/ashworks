// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.EcmaType`
//! (Java enum of ECMA type tags with class names).

use crate::flash::EcmaValue;

/// ECMA type tag (Java `EcmaType` enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcmaType {
    /// Java `NULL` (class name null).
    Null,
    /// Java `STRING`.
    Str,
    /// Java `NUMBER`.
    Number,
    /// Java `UNDEFINED` (class name null).
    Undefined,
    /// Java `OBJECT`.
    Object,
    /// Java `BOOLEAN`.
    Boolean,
    /// Java `FLOAT`.
    Float,
    /// Java `FLOAT4`.
    Float4,
}

impl EcmaType {
    /// Java `getClassName()` (null for `NULL`/`UNDEFINED`).
    #[must_use]
    pub fn class_name(&self) -> Option<&'static str> {
        match self {
            Self::Null | Self::Undefined => None,
            Self::Str => Some("String"),
            Self::Number => Some("Number"),
            Self::Object => Some("Object"),
            Self::Boolean => Some("Boolean"),
            Self::Float => Some("float"),
            Self::Float4 => Some("float4"),
        }
    }

    /// Java `getProperty`: only `String.length` is
    /// modeled upstream; everything else is null (port
    /// `None`). Length counts UTF-16 code units.
    #[must_use]
    pub fn get_property(&self, value: Option<&EcmaValue>, prop_name: &str) -> Option<EcmaValue> {
        if *self == Self::Str && prop_name == "length" {
            let text = value.map_or_else(|| "null".to_string(), EcmaValue::to_string_value);
            let length = text.encode_utf16().count();
            #[expect(
                clippy::cast_precision_loss,
                reason = "string length is exactly representable for realistic lengths"
            )]
            let number = length as f64;
            return Some(EcmaValue::Number(number));
        }
        None
    }
}
