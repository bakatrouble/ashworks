// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.text.format.EndTextFormatRecord`.

/// End text-format record (Java
/// `EndTextFormatRecord`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EndTextFormatRecord;

impl EndTextFormatRecord {
    /// Record id (Java `getFormatRecordId`: 0).
    #[must_use]
    pub const fn get_format_record_id(&self) -> i32 {
        0
    }
}
