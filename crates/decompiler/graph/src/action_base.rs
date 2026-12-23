// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared action state (Java `Action` fields +
//! `ActionBase` port core; split from `action`
//! for the <400-line layout limit — mapping in
//! the port map).
//!
//! Documented deviations: see the `action`
//! module doc (charset UTF-8 stand-in).

use std::cell::Cell;

/// Shared action state (Java `Action` fields).
#[derive(Debug, Clone)]
pub struct ActionBase {
    /// Action type identifier (Java `actionCode`).
    pub action_code: i32,
    /// Length of action data (Java `actionLength`).
    pub action_length: i32,
    /// Charset (Java `charset`).
    pub charset: String,
    /// Address of this action (Java `address`).
    pub address: i64,
    /// File offset (Java `fileOffset`, default -1).
    pub file_offset: i64,
    ignored: Cell<bool>,
    virtual_address: Cell<i64>,
}

impl ActionBase {
    /// Constructs the base state (Java `(actionCode,
    /// actionLength, charset)` constructor).
    #[must_use]
    pub fn new(action_code: i32, action_length: i32, charset: &str) -> Self {
        Self {
            action_code,
            action_length,
            charset: charset.to_string(),
            address: 0,
            file_offset: -1,
            ignored: Cell::new(false),
            virtual_address: Cell::new(-1),
        }
    }

    /// Total length including header (Java
    /// `getTotalActionLength`).
    #[must_use]
    pub const fn get_total_action_length(&self) -> i32 {
        self.action_length + 1 + (if self.action_code >= 0x80 { 2 } else { 0 })
    }

    /// Byte length for a content length (Java
    /// `getBytesLength`: content + 1 or 3 header bytes).
    #[must_use]
    pub const fn bytes_length_for(&self, content_length: i32) -> i32 {
        content_length + (if self.action_code >= 0x80 { 3 } else { 1 })
    }

    /// Updates `actionLength` from the content length
    /// (Java `updateLength`).
    pub fn update_length(&mut self, content_length: i32) {
        let length = self.bytes_length_for(content_length);
        self.action_length = length - 1 - (if self.action_code >= 0x80 { 2 } else { 0 });
    }

    /// Whether ignored (Java `isIgnored`).
    #[must_use]
    pub fn is_ignored(&self) -> bool {
        self.ignored.get()
    }

    /// Sets ignored (Java `setIgnored`; the `pos`
    /// sub-position is not modeled, as in Java's base).
    pub fn set_ignored(&self, ignored: bool) {
        self.ignored.set(ignored);
    }

    /// Virtual address (Java `getVirtualAddress`).
    #[must_use]
    pub fn get_virtual_address(&self) -> i64 {
        self.virtual_address.get()
    }

    /// Sets virtual address (Java `setVirtualAddress`).
    pub fn set_virtual_address(&self, virtual_address: i64) {
        self.virtual_address.set(virtual_address);
    }
}
