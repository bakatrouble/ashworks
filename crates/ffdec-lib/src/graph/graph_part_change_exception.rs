// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPartChangeException`:
//! a graph part changed shape mid-translation; carries the output
//! produced so far and the IP (Java holds references; Rust owns).

use std::fmt;

use crate::graph::graph_target_item::GraphTargetItem;

/// Exception when part of the graph is changed (Java
/// `GraphPartChangeException`).
pub struct GraphPartChangeException {
    ip: i32,
    output: Vec<Box<dyn GraphTargetItem>>,
}

impl GraphPartChangeException {
    /// Constructs a new graph part change exception (Java
    /// constructor).
    #[must_use]
    pub fn new(output: Vec<Box<dyn GraphTargetItem>>, ip: i32) -> Self {
        Self { ip, output }
    }

    /// IP (Java `getIp()`).
    #[must_use]
    pub fn get_ip(&self) -> i32 {
        self.ip
    }

    /// Output (Java `getOutput()`).
    #[must_use]
    pub fn get_output(&self) -> &[Box<dyn GraphTargetItem>] {
        &self.output
    }

    /// Consumes the exception, returning the output.
    #[must_use]
    pub fn into_output(self) -> Vec<Box<dyn GraphTargetItem>> {
        self.output
    }
}

impl fmt::Display for GraphPartChangeException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Graph part changed at ip {}", self.ip)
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

impl std::error::Error for GraphPartChangeException {}
