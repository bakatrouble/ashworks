// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.SwfOpenException`
//! (Java `IOException` subclass).

/// SWF open exception (Java `SwfOpenException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .message)]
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
