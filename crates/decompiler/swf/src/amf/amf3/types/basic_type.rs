// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.BasicType`.

use std::fmt;

use super::Amf3ValueType;

/// Basic AMF3 types (Java enum `BasicType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BasicType {
    /// Null (Java `NULL`).
    Null,
    /// Undefined (Java `UNDEFINED`).
    Undefined,
    /// Unknown — special type for errors while reading
    /// (Java `UNKNOWN`).
    Unknown,
}

impl Amf3ValueType for BasicType {}

impl fmt::Display for BasicType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Null => "null",
            Self::Undefined => "undefined",
            Self::Unknown => "unknown",
        };
        write!(f, "{text}")
    }
}
