// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.PrevNextWalker` (interface).

use crate::graph::graph_part::GraphPartRef;

/// Prev/next walker over graph parts (Java `PrevNextWalker`).
pub trait PrevNextWalker {
    /// Previous parts of `node` (Java `getPrev`).
    fn get_prev(&self, node: &GraphPartRef) -> Vec<GraphPartRef>;
    /// Next parts of `node` (Java `getNext`).
    fn get_next(&self, node: &GraphPartRef) -> Vec<GraphPartRef>;
}
