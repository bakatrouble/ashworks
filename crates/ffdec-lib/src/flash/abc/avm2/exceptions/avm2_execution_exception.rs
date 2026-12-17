// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.exceptions.AVM2ExecutionException`.

use std::fmt;

/// AVM2 execution exception (Java
/// `AVM2ExecutionException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Avm2ExecutionException {
    /// Detail message (Java exception message).
    pub message: String,
}

impl Avm2ExecutionException {
    /// Constructs with a detail message (Java
    /// constructor).
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for Avm2ExecutionException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Avm2ExecutionException {}
