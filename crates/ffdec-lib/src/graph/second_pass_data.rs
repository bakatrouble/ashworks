// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.SecondPassData`.

use std::collections::HashSet;

use crate::graph::graph_part::GraphPartRef;

/// Second pass data (Java `SecondPassData`).
#[derive(Debug, Default, Clone)]
pub struct SecondPassData {
    /// List of cases for each switch statement
    /// (Java `switchCases`).
    pub switch_cases: Vec<Vec<GraphPartRef>>,
    /// List of breaks of each switch statement
    /// (Java `switchBreaks`).
    pub switch_breaks: Vec<GraphPartRef>,
    /// Instruction positions targeted by unstructured jumps in the
    /// first pass (Java `gotoTargetIps`).
    pub goto_target_ips: HashSet<i32>,
}

impl SecondPassData {
    /// Constructs empty second pass data (Java field defaults).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}
