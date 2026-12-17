// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ExitItem`: marker
//! interface for commands like return, throw, etc.

/// Exit item interface (Java `ExitItem`).
pub trait ExitItem {}

use crate::graph::graph_target_item::GraphTargetItem;

/// Whether `item` is an exit item (Java `instanceof ExitItem`).
/// `ScriptEndItem` is the only implementor ported so far; flash
/// exit items (return/throw) register here as they land.
pub fn is_exit_item(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<crate::graph::model::script_end_item::ScriptEndItem>()
        .is_some()
}
