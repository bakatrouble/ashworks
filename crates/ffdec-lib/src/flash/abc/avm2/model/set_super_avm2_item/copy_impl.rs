// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::SetSuperAvm2Item;
use crate::graph::item_arena::ItemArena;

impl SetSuperAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            property_name: self.property_name,
            declaration: self.declaration.as_ref().map(|v| Box::new(v.arena_copy())),
            compound_value: self.compound_value,
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item,
            call_type: self.call_type,
            is_static: self.is_static,
        }
    }
}

impl SetSuperAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            property_name: arena.copy_subtree(self.property_name),
            declaration: self
                .declaration
                .as_ref()
                .map(|v| Box::new(v.arena_copy_mapped(arena))),
            compound_value: self.compound_value.map(|id| arena.copy_subtree(id)),
            compound_operator: self.compound_operator.clone(),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            call_type: self.call_type.map(|id| arena.copy_subtree(id)),
            is_static: self.is_static,
        }
    }
}
