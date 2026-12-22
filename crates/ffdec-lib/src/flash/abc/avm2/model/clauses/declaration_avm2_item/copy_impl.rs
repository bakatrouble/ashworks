// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use crate::flash::abc::avm2::model::avm2_item::Avm2ItemBase;

use super::DeclarationAvm2Item;

impl DeclarationAvm2Item {
    /// Constructs the item (Java constructor; source
    /// and precedence come from the assignment).
    #[must_use]
    pub fn new(
        assignment: crate::graph::item_arena::ItemId,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        let precedence =
            crate::graph::item_arena::with_item(assignment, |item| item.get_precedence())
                .unwrap_or_default();
        let mut avm2 = Avm2ItemBase::new_with_value(None, None, precedence, None);
        avm2.base.src = crate::graph::item_arena::with_item(assignment, |item| item.get_src())
            .unwrap_or_default();
        avm2.base.line_start_item =
            crate::graph::item_arena::with_item(assignment, |item| item.get_line_start_item())
                .unwrap_or_default();
        Self {
            avm2,
            assignment,
            type_item,
            type_is_null: false,
            type_is_undefined: false,
            type_is_numeric_default: false,
            show_value: true,
        }
    }

    /// Constructs the item without a type (Java
    /// single-argument constructor).
    #[must_use]
    pub fn new_without_type(assignment: crate::graph::item_arena::ItemId) -> Self {
        Self::new(assignment, None)
    }
}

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
