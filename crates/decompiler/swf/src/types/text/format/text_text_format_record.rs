// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.text.format.TextTextFormatRecord`.

use crate::numconv::wrap_i32_usize;

/// Text text-format record (Java
/// `TextTextFormatRecord`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextTextFormatRecord {
    /// Text payload (Java `text`, default `""`).
    pub text: String,
}

impl TextTextFormatRecord {
    /// Record id (Java `getFormatRecordId`: text
    /// length — Java `String.length()`, UTF-16
    /// units; the port counts chars, astral
    /// divergence documented).
    #[must_use]
    pub fn get_format_record_id(&self) -> i32 {
        wrap_i32_usize(self.text.chars().count())
    }
}
