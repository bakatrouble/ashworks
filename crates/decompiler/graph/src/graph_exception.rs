// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphException`.
//!
//! Despite the name this is a *data* class in Java (not thrown):
//! a try/catch exception range `start..end` with handler `target` IP.

/// Exception range in a graph (Java `GraphException`, data only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GraphException {
    /// Start IP of the thrown block (Java `start`).
    pub start: i32,
    /// End IP of the thrown block (Java `end`).
    pub end: i32,
    /// Target IP to go to when the exception is thrown (Java `target`).
    pub target: i32,
}

impl GraphException {
    /// Constructs a new exception range (Java constructor).
    #[must_use]
    pub const fn new(start: i32, end: i32, target: i32) -> Self {
        Self { start, end, target }
    }

    /// Whether `ip` lies in `start..=end`.
    #[must_use]
    pub fn contains(&self, ip: i32) -> bool {
        ip >= self.start && ip <= self.end
    }
}
