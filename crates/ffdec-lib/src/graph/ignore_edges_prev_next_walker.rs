// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.IgnoreEdgesPrevNextWalker`.
//!
//! Java removes ignored-edge endpoints from the list returned by
//! the delegate — with `BasicPrevNextWalker` that list is the
//! part's live `refs`/`nextParts`, so Java mutates the graph as a
//! side effect. Rust returns a filtered copy and does not mutate
//! the part (documented deviation; behavior-equal for read-only
//! walkers, safer for writers — see file map).

use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::prev_next_walker::PrevNextWalker;

/// Walker ignoring a set of edges (Java
/// `IgnoreEdgesPrevNextWalker`).
pub struct IgnoreEdgesPrevNextWalker {
    /// Ignored edges, keyed by endpoint `(start, end)` pairs
    /// (Java `backEdges` set of `GraphPartEdge`).
    pub ignored: Vec<GraphPartEdge>,
    /// Delegate walker (Java `prevNextWalker`).
    pub delegate: Box<dyn PrevNextWalker>,
}

impl IgnoreEdgesPrevNextWalker {
    /// Constructs the walker (Java constructor).
    #[must_use]
    pub fn new(ignored: Vec<GraphPartEdge>, delegate: Box<dyn PrevNextWalker>) -> Self {
        Self { ignored, delegate }
    }

    fn is_ignored(&self, from: &GraphPartRef, to: &GraphPartRef) -> bool {
        self.ignored.iter().any(|edge| {
            edge.key()
                == crate::graph::graph_part_edge::GraphPartEdge::new(from.clone(), to.clone()).key()
        })
    }
}

impl PrevNextWalker for IgnoreEdgesPrevNextWalker {
    fn get_prev(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        self.delegate
            .get_prev(node)
            .into_iter()
            .filter(|prev| !self.is_ignored(prev, node))
            .collect()
    }

    fn get_next(&self, node: &GraphPartRef) -> Vec<GraphPartRef> {
        self.delegate
            .get_next(node)
            .into_iter()
            .filter(|next| !self.is_ignored(node, next))
            .collect()
    }
}
