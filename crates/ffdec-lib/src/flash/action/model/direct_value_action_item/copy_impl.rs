// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;

impl DirectValueActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
            constants: self.constants.clone(),
            computed_reg_value: self.computed_reg_value.map(|id| arena.copy_subtree(id)),
        }
    }
}
