// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::SetSlotAvm2Item;
use crate::graph::item_arena::ItemArena;

impl SetSlotAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: self.scope,
            declaration: self.declaration.as_ref().map(|v| Box::new(v.arena_copy())),
            slot_object: self.slot_object,
            slot_index: self.slot_index,
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
        }
    }
}

impl SetSlotAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: arena.copy_subtree(self.scope),
            declaration: self
                .declaration
                .as_ref()
                .map(|v| Box::new(v.arena_copy_mapped(arena))),
            slot_object: arena.copy_subtree(self.slot_object),
            slot_index: self.slot_index,
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}
