// SPDX-License-Identifier: LGPL-3.0-or-later
//! `arena_copy` for `DirectValueActionItem` (split of
//! `mod.rs` for the layout limit).

use super::DirectValueActionItem;

impl DirectValueActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
            constants: self.constants.clone(),
            computed_reg_value: self.computed_reg_value,
        }
    }
}
