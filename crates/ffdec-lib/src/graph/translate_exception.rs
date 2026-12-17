// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TranslateException`.
//!
//! Java: unchecked exception with a detail message. Rust: a plain
//! error type; ported code that throws it in Java returns it as
//! `Err(...)` only where the Java signature already propagates a
//! checked/wrapped form, otherwise it panics-free records it via
//! `Result` at the same call sites (documented per file).

use std::fmt;

/// Translate exception (Java `TranslateException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct TranslateException {
    message: String,
}

impl TranslateException {
    /// Constructs a new translate exception with the detail message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The detail message (Java `getMessage()`).
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for TranslateException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
