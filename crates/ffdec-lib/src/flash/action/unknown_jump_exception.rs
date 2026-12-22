// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/UnknownJumpException.java`:
//! raised when a jump target cannot be resolved.
//!
//! Documented deviation: Java's raw `Stack` /
//! `List<ActionItem>` fields port as owned item vectors
//! (the port stack is a typed `TranslateStack`, not the
//! raw Java Stack).

/// Unknown jump (Java `UnknownJumpException`).
use crate::graph::item_arena::ItemId;
#[derive(Debug, thiserror::Error)]
#[error("Unknown jump to {}", .addr)]
pub struct UnknownJumpException {
    /// Stack snapshot at failure (Java `stack`).
    pub stack: Vec<ItemId>,
    /// Address jumped to (Java `addr`).
    pub addr: i64,
    /// Output produced before the failure (Java
    /// `output`).
    pub output: Vec<ItemId>,
}

impl UnknownJumpException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(stack: Vec<ItemId>, addr: i64, output: Vec<ItemId>) -> Self {
        Self {
            stack,
            addr,
            output,
        }
    }
}
