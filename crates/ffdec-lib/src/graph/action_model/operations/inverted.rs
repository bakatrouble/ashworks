// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.Inverted`.

/// Inverted interface (Java `Inverted`).
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
pub trait Inverted {
    /// Inverts the item (Java `invert(GraphSourceItem)`).
    fn invert(&self, src: Option<SourceId>, self_id: ItemId) -> ItemId;
}
