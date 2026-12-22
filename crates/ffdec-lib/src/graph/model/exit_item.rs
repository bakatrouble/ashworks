// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ExitItem`: marker
//! interface for commands like return, throw, etc.

/// Exit item interface (Java `ExitItem`).
use crate::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use crate::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::model::script_end_item::ScriptEndItem;
pub trait ExitItem {}

/// Whether `item` is an exit item (Java `instanceof ExitItem`).
/// `ScriptEndItem` and the flash return/throw items register
/// here; further flash exit items join as they land.
#[must_use]
pub fn is_exit_item(item_id: ItemId) -> bool {
    with_item(item_id, |item| {
        let any = item.as_any();
        any.downcast_ref::<ScriptEndItem>().is_some()
            || any.downcast_ref::<ReturnValueAvm2Item>().is_some()
            || any.downcast_ref::<ReturnVoidAvm2Item>().is_some()
            || any.downcast_ref::<ThrowAvm2Item>().is_some()
            || any.downcast_ref::<InvalidAvm2Item>().is_some()
    })
    .unwrap_or_default()
}
