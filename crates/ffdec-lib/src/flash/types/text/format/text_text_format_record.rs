// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.text.format.TextTextFormatRecord`.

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
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "Java int length cast; text lengths fit i32 in practice"
        )]
        {
            self.text.chars().count() as i32
        }
    }
}
