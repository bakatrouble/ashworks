// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.Inverted`.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

/// Inverted interface (Java `Inverted`).
pub trait Inverted {
    /// Inverts the item (Java `invert(GraphSourceItem)`).
    fn invert(
        &self,
        src: Option<Rc<dyn GraphSourceItem>>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId;
}
