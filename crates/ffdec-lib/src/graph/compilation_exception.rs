// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.CompilationException`.
//!
//! Java: checked exception carrying `line` and `text`, message
//! `"Compilation error on line <line>: <message>"`.

use std::fmt;

/// Compilation exception (Java `CompilationException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct CompilationException {
    /// Line number (Java `line`).
    pub line: i32,
    /// Error message (Java `text`).
    pub text: String,
}

impl CompilationException {
    /// Constructs a new compilation exception (Java constructor).
    pub fn new(message: impl Into<String>, line: i32) -> Self {
        Self {
            line,
            text: message.into(),
        }
    }
}

impl fmt::Display for CompilationException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Compilation error on line {}: {}", self.line, self.text)
    }
}
