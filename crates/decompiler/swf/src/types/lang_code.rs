// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.LANGCODE`.

use std::fmt;

/// Language code (Java `LANGCODE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LangCode {
    /// Language code byte (Java `languageCode`).
    pub language_code: i32,
}

impl LangCode {
    /// Constructs from a code (Java `(int)`
    /// constructor).
    #[must_use]
    pub const fn new(language_code: i32) -> Self {
        Self { language_code }
    }
}

impl fmt::Display for LangCode {
    /// Java `LANGCODE.toString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[LANGCODE:{}]", self.language_code)
    }
}
