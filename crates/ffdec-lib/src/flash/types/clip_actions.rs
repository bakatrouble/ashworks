// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.CLIPACTIONS`.
//! Documented deferral: `CLIPACTIONRECORD`
//! parsing (needs the AS1/2 action model); the
//! records payload is kept as raw bytes.

use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::clip_event_flags::ClipEventFlags;

/// Clip actions block (Java `CLIPACTIONS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipActions {
    /// Reserved UI16 (Java `reserved`).
    pub reserved: i32,
    /// All event flags (Java `allEventFlags`).
    pub all_event_flags: ClipEventFlags,
    /// Raw clip-action records payload (Java
    /// `clipActionRecords`, unparsed — deferred).
    pub records_data: ByteArrayRange,
}

impl ClipActions {
    /// Fresh block with empty records (Java
    /// no-arg constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            reserved: 0,
            all_event_flags: ClipEventFlags::default(),
            records_data: ByteArrayRange::empty(),
        }
    }
}

impl Default for ClipActions {
    fn default() -> Self {
        Self::new()
    }
}
