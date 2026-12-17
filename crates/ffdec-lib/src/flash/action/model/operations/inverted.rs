// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.Inverted`.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;

/// Inverted interface (Java `Inverted`).
pub trait Inverted {
    /// Inverts the item (Java `invert(GraphSourceItem)`).
    fn invert(&self, src: Option<Rc<dyn GraphSourceItem>>) -> Box<dyn GraphTargetItem>;
}
