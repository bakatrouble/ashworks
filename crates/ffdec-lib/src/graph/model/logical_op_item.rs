// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LogicalOpItem`:
//! inverts the logical operation.

/// Logical operation item interface (Java `LogicalOpItem`).
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
pub trait LogicalOpItem {
    /// Inverts the logical operation (Java `invert(GraphSourceItem)`).
    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId;
}
