// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ExitItem`: marker
//! interface for commands like return, throw, etc.

/// Exit item interface (Java `ExitItem`).
pub trait ExitItem {}

use crate::graph::graph_target_item::GraphTargetItem;

/// Whether `item` is an exit item (Java `instanceof ExitItem`).
/// `ScriptEndItem` and the flash return/throw items register
/// here; further flash exit items join as they land.
pub fn is_exit_item(item: &dyn GraphTargetItem) -> bool {
    let any = item.as_any();
    any.downcast_ref::<crate::graph::model::script_end_item::ScriptEndItem>()
        .is_some()
        || any
            .downcast_ref::<
                crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item,
            >()
            .is_some()
        || any
            .downcast_ref::<
                crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item,
            >()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item>()
            .is_some()
}
