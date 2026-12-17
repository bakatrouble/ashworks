// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ParseException`
//! (abstract base; only the fields the AMF importer uses).

use std::fmt;

/// Parse exception base (Java `ParseException`).
#[derive(Debug, Clone, PartialEq)]
pub struct ParseException {
    /// Line number where the exception occurred (Java `line`).
    pub line: i64,
    /// Position in the code where the exception occurred,
    /// -1 where unknown (Java `position`).
    pub position: i64,
    /// Text of the exception (Java `text`).
    pub text: String,
}

impl ParseException {
    /// Constructs the exception (Java `(String, long)`).
    #[must_use]
    pub fn new(text: &str, line: i64) -> Self {
        Self {
            line,
            position: -1,
            text: text.to_string(),
        }
    }

    /// Constructs with position (Java `(String, long, long)`).
    #[must_use]
    pub fn with_position(text: &str, line: i64, position: i64) -> Self {
        Self {
            line,
            position,
            text: text.to_string(),
        }
    }
}

impl fmt::Display for ParseException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} on line {}", self.text, self.line)
    }
}

impl std::error::Error for ParseException {}
