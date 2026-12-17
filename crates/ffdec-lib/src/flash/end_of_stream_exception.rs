// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.EndOfStreamException`
//! (Java `IOException` subclass).

use std::fmt;

/// End of stream exception (Java
/// `EndOfStreamException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndOfStreamException {
    /// Message (Java exception message).
    pub message: String,
}

impl EndOfStreamException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            message: "Premature end of the stream reached".to_string(),
        }
    }
}

impl Default for EndOfStreamException {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for EndOfStreamException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for EndOfStreamException {}
