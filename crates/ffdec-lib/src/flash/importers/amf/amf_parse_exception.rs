// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.importers.amf.AmfParseException`
//! (extends the ported `flash::parse_exception::ParseException`).

use std::fmt;

use crate::flash::parse_exception::ParseException;

/// AMF parse failure (Java `AmfParseException`).
#[derive(Debug, Clone, PartialEq)]
pub struct AmfParseException {
    /// Wrapped base exception fields (Java inheritance).
    pub base: ParseException,
}

impl AmfParseException {
    /// Constructs the exception (Java `(String, long)`).
    #[must_use]
    pub fn new(text: &str, line: i64) -> Self {
        Self {
            base: ParseException::new(text, line),
        }
    }

    /// Line number (Java inherited `line` field).
    #[must_use]
    pub const fn line(&self) -> i64 {
        self.base.line
    }

    /// Text (Java inherited `text` field).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.base.text
    }
}

impl fmt::Display for AmfParseException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.base)
    }
}

impl std::error::Error for AmfParseException {}

impl From<ParseException> for AmfParseException {
    fn from(base: ParseException) -> Self {
        Self { base }
    }
}
