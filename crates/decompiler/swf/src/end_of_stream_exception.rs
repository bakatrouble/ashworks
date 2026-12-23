// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.EndOfStreamException`
//! (Java `IOException` subclass).

/// End of stream exception (Java
/// `EndOfStreamException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .message)]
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
