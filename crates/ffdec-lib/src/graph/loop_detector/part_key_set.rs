// SPDX-License-Identifier: LGPL-3.0-or-later
//! Membership mirror for part lists (split of
//! `LoopDetector.java` support code): Java
//! `Set<GraphPart>` semantics over `(start, end)` keys
//! (`GraphPart.java:362-387` equals/hashCode).

use std::collections::HashSet;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph_part::{GraphPartRef, part_key};

/// Membership mirror of a part list by `(start, end)` key
/// (exactly `contains_part` membership). Linear scans made
/// loop detection quadratic on large graphs (corpus run
/// idx 3204 stacks in `find_loop_break`, FLEX-335); Java
/// pays hash-set membership at these sites.
pub(crate) struct PartKeySet {
    keys: HashSet<(i32, i32), FastBuildHasher>,
}

impl PartKeySet {
    /// Builds the mirror for `parts`.
    #[must_use]
    pub fn from_parts(parts: &[GraphPartRef]) -> Self {
        Self {
            keys: parts.iter().map(part_key).collect(),
        }
    }

    /// Whether a part with the same `(start, end)` key is
    /// present (Java `Set.contains`).
    #[must_use]
    pub fn contains(&self, part: &GraphPartRef) -> bool {
        self.keys.contains(&part_key(part))
    }

    /// Inserts `part`'s key; true when newly inserted
    /// (mirrors insert-if-absent Vec building).
    pub fn insert(&mut self, part: &GraphPartRef) -> bool {
        self.keys.insert(part_key(part))
    }
}
