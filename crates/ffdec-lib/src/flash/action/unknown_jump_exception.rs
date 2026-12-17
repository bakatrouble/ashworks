// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/UnknownJumpException.java`:
//! raised when a jump target cannot be resolved.
//!
//! Documented deviation: Java's raw `Stack` /
//! `List<ActionItem>` fields port as owned item vectors
//! (the port stack is a typed `TranslateStack`, not the
//! raw Java Stack).

use crate::graph::graph_target_item::GraphTargetItem;

/// Unknown jump (Java `UnknownJumpException`).
#[derive(Debug)]
pub struct UnknownJumpException {
    /// Stack snapshot at failure (Java `stack`).
    pub stack: Vec<Box<dyn GraphTargetItem>>,
    /// Address jumped to (Java `addr`).
    pub addr: i64,
    /// Output produced before the failure (Java
    /// `output`).
    pub output: Vec<Box<dyn GraphTargetItem>>,
}

impl UnknownJumpException {
    /// Constructs the exception (Java constructor).
    #[must_use]
    pub fn new(
        stack: Vec<Box<dyn GraphTargetItem>>,
        addr: i64,
        output: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            stack,
            addr,
            output,
        }
    }
}

impl std::fmt::Display for UnknownJumpException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Unknown jump to {}", self.addr)
    }
}

impl std::error::Error for UnknownJumpException {}
