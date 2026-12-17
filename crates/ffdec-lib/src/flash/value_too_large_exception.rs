// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ValueTooLargeException`
//! (Java `IllegalArgumentException` subclass). The
//! Java `Object` value ports as its rendered string
//! (same stance as the other exception ports); the
//! message keeps the upstream format
//! `"Value is too large for <type>: <value>"`.

use std::fmt;

/// Value too large exception (Java
/// `ValueTooLargeException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTooLargeException {
    /// Type name (Java `type`).
    pub type_name: String,
    /// Rendered value (Java `value` as `Object`).
    pub value: String,
    /// Message (Java exception message).
    pub message: String,
}

impl ValueTooLargeException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(type_name: &str, value: i64) -> Self {
        Self {
            type_name: type_name.to_string(),
            value: value.to_string(),
            message: format!("Value is too large for {type_name}: {value}"),
        }
    }

    /// Type accessed (Java `getType`).
    #[must_use]
    pub fn get_type(&self) -> &str {
        &self.type_name
    }

    /// Offending value, rendered (Java `getValue`).
    #[must_use]
    pub fn get_value(&self) -> &str {
        &self.value
    }
}

impl fmt::Display for ValueTooLargeException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ValueTooLargeException {}
