// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphSourceItemPos`:
//! a graph source item with a position.

use crate::graph::item_arena::SourceId;

/// Graph source item with a position (Java `GraphSourceItemPos`).
#[derive(Debug)]
pub struct GraphSourceItemPos {
    /// Source item (Java `item`).
    pub item: SourceId,
    /// Position (Java `pos`).
    pub pos: i32,
}

impl GraphSourceItemPos {
    /// Constructs a `GraphSourceItemPos` (Java constructor).
    #[must_use]
    pub fn new(item: SourceId, pos: i32) -> Self {
        Self { item, pos }
    }
}
