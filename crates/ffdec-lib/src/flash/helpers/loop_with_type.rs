// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.helpers.LoopWithType`:
//! loop bookkeeping for the nul-writer label-usage pass.

/// Loop type - loop (Java `LOOP_TYPE_LOOP`).
pub const LOOP_TYPE_LOOP: i32 = 0;
/// Loop type - switch (Java `LOOP_TYPE_SWITCH`).
pub const LOOP_TYPE_SWITCH: i32 = 1;

/// Loop entry on the nul-writer loop stack (Java `LoopWithType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopWithType {
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    /// Loop type (Java `type`).
    pub loop_type: i32,
    /// Used flag: a break/continue needed this loop's label
    /// (Java `used`).
    pub used: bool,
}

impl LoopWithType {
    /// Constructs a loop entry (Java default fields).
    #[must_use]
    pub fn new(loop_id: i64, loop_type: i32) -> Self {
        Self {
            loop_id,
            loop_type,
            used: false,
        }
    }
}
