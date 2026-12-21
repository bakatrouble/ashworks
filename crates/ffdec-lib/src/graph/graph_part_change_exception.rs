// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPartChangeException`:
//! a graph part changed shape mid-translation; carries the output
//! produced so far and the IP (Java holds references; Rust owns).

use std::fmt;

/// Exception when part of the graph is changed (Java
/// `GraphPartChangeException`).
#[derive(thiserror::Error)]
#[error("Graph part changed at ip {}", .ip)]
pub struct GraphPartChangeException {
    ip: i32,
    output: Vec<crate::graph::item_arena::ItemId>,
}

impl GraphPartChangeException {
    /// Constructs a new graph part change exception (Java
    /// constructor).
    #[must_use]
    pub fn new(output: Vec<crate::graph::item_arena::ItemId>, ip: i32) -> Self {
        Self { ip, output }
    }

    /// IP (Java `getIp()`).
    #[must_use]
    pub fn get_ip(&self) -> i32 {
        self.ip
    }

    /// Output (Java `getOutput()`).
    #[must_use]
    pub fn get_output(&self) -> &[crate::graph::item_arena::ItemId] {
        &self.output
    }

    /// Consumes the exception, returning the output.
    #[must_use]
    pub fn into_output(self) -> Vec<crate::graph::item_arena::ItemId> {
        self.output
    }
}
impl fmt::Debug for GraphPartChangeException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GraphPartChangeException")
            .field("ip", &self.ip)
            .field("output_len", &self.output.len())
            .finish()
    }
}
