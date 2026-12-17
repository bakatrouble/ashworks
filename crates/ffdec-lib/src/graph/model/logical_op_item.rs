// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.LogicalOpItem`:
//! inverts the logical operation.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;

/// Logical operation item interface (Java `LogicalOpItem`).
pub trait LogicalOpItem {
    /// Inverts the logical operation (Java `invert(GraphSourceItem)`).
    fn invert(&self, src: Option<Rc<dyn GraphSourceItem>>) -> Box<dyn GraphTargetItem>;
}
