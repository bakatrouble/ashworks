// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::DeclarationAvm2Item;

impl DeclarationAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            assignment: self.assignment,
            type_item: self.type_item,
            type_is_null: self.type_is_null,
            type_is_undefined: self.type_is_undefined,
            type_is_numeric_default: self.type_is_numeric_default,
            show_value: self.show_value,
        }
    }
}

impl DeclarationAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            assignment: arena.copy_subtree(self.assignment),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
            type_is_null: self.type_is_null,
            type_is_undefined: self.type_is_undefined,
            type_is_numeric_default: self.type_is_numeric_default,
            show_value: self.show_value,
        }
    }
}
