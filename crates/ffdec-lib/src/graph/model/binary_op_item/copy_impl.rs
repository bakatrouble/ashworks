// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::BinaryOpItemBase;
use crate::graph::item_arena::ItemArena;

impl BinaryOpItemBase {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            left_side: self.left_side,
            right_side: self.right_side,
            operator: self.operator.clone(),
            coerce_left: self.coerce_left.clone(),
            coerce_right: self.coerce_right.clone(),
        }
    }
}

impl BinaryOpItemBase {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            left_side: arena.copy_subtree(self.left_side),
            right_side: arena.copy_subtree(self.right_side),
            operator: self.operator.clone(),
            coerce_left: self.coerce_left.clone(),
            coerce_right: self.coerce_right.clone(),
        }
    }
}
