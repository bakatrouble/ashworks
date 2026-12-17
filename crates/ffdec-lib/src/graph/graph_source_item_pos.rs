// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphSourceItemPos`:
//! a graph source item with a position.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

/// Graph source item with a position (Java `GraphSourceItemPos`).
#[derive(Debug)]
pub struct GraphSourceItemPos {
    /// Source item (Java `item`).
    pub item: Rc<dyn GraphSourceItem>,
    /// Position (Java `pos`).
    pub pos: i32,
}

impl GraphSourceItemPos {
    /// Constructs a `GraphSourceItemPos` (Java constructor).
    pub fn new(item: Rc<dyn GraphSourceItem>, pos: i32) -> Self {
        Self { item, pos }
    }
}
