// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TranslateException`.
//!
//! Java: unchecked exception with a detail message. Rust: a plain
//! error type; ported code that throws it in Java returns it as
//! `Err(...)` only where the Java signature already propagates a
//! checked/wrapped form, otherwise it panics-free records it via
//! `Result` at the same call sites (documented per file).

/// Translate exception (Java `TranslateException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", .message)]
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

/// Panics with a boxed [`TranslateException`] payload
/// (Java `throw new TranslateException(...)` at a site
/// whose ported signature cannot return `Result`).
/// Batch seams map the boxed-error payload via
/// `panic_message` into a typed per-body failure with
/// the same message text.
pub fn panic_translate(message: impl Into<String>) -> ! {
    std::panic::panic_any(Box::<dyn std::error::Error + Send + Sync>::from(Box::new(
        TranslateException::new(message),
    )))
}
