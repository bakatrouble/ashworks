// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPartEdge`: an edge
//! between two graph parts. Java equality/hash use `GraphPart`
//! equality (`(start, end)`); here [`GraphPartEdge::key`] is the
//! set/map key.

use std::fmt;

use crate::graph::graph_part::{GraphPartRef, part_eq, part_key};

/// Edge of a graph (Java `GraphPartEdge`).
#[derive(Debug, Clone)]
pub struct GraphPartEdge {
    /// From part (Java `from`).
    pub from: GraphPartRef,
    /// To part (Java `to`).
    pub to: GraphPartRef,
}

impl GraphPartEdge {
    /// Constructs a new edge (Java constructor).
    pub fn new(from: GraphPartRef, to: GraphPartRef) -> Self {
        Self { from, to }
    }

    /// `(from key, to key)` set/map key (Java equals/hashCode).
    #[must_use]
    pub fn key(&self) -> ((i32, i32), (i32, i32)) {
        (part_key(&self.from), part_key(&self.to))
    }

    /// Java `equals` (both endpoints `(start, end)`-equal).
    #[must_use]
    pub fn edge_eq(&self, other: &GraphPartEdge) -> bool {
        part_eq(&self.from, &other.from) && part_eq(&self.to, &other.to)
    }

    /// Java `hashCode()`.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash = 3;
        hash = 79 * hash + crate::graph::graph_part::part_hash(&self.from);
        hash = 79 * hash + crate::graph::graph_part::part_hash(&self.to);
        hash
    }
}

impl fmt::Display for GraphPartEdge {
    /// Java `toString()`: `from -> to`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} -> {}", self.from.borrow(), self.to.borrow())
    }
}
