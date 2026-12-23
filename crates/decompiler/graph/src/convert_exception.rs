// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.ConvertException`
//! (Java runtime exception; message is
//! `"{s} on line {line}"`).

use std::fmt;

/// Convert exception (Java `ConvertException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertException {
    /// Message (Java exception message).
    pub message: String,
    /// Line number (Java `line`).
    pub line: i32,
}

impl ConvertException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(message: &str, line: i32) -> Self {
        Self {
            message: format!("{message} on line {line}"),
            line,
        }
    }
}

impl fmt::Display for ConvertException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ConvertException {}
