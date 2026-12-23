// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.text.format.TextFormatRecord`
//! (Java interface → enum over the concrete
//! record classes).

use super::control_text_format_record::ControlTextFormatRecord;
use super::end_text_format_record::EndTextFormatRecord;
use super::text_text_format_record::TextTextFormatRecord;

/// Text format record (Java `TextFormatRecord`
/// interface).
#[derive(Debug, Clone, PartialEq)]
pub enum TextFormatRecord {
    /// Control record (Java `ControlTextFormatRecord`).
    Control(ControlTextFormatRecord),
    /// Text record (Java `TextTextFormatRecord`).
    Text(TextTextFormatRecord),
    /// End marker (Java `EndTextFormatRecord`).
    End(EndTextFormatRecord),
}

impl TextFormatRecord {
    /// Record id (Java `getFormatRecordId`).
    #[must_use]
    pub fn get_format_record_id(&self) -> i32 {
        match self {
            Self::Control(record) => record.get_format_record_id(),
            Self::Text(record) => record.get_format_record_id(),
            Self::End(record) => record.get_format_record_id(),
        }
    }
}
