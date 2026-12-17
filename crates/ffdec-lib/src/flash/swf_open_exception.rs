// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.SwfOpenException`
//! (Java `IOException` subclass).

use std::fmt;

/// SWF open exception (Java `SwfOpenException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwfOpenException {
    /// Message (Java exception message).
    pub message: String,
}

impl SwfOpenException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(message: &str) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}

impl fmt::Display for SwfOpenException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for SwfOpenException {}
