// SPDX-License-Identifier: LGPL-3.0-or-later
//! Manual `Clone` for `DirectValueActionItem` (split of
//! `mod.rs` for the layout limit).

use super::DirectValueActionItem;

impl Clone for DirectValueActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
            constants: self.constants.clone(),
            computed_reg_value: self.computed_reg_value,
        }
    }
}
