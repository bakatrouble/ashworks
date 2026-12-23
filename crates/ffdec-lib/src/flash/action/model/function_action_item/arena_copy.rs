// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generated `arena_copy` / `arena_copy_mapped` impls
//! (split for the layout limit).

use super::FunctionActionItem;
use crate::graph::item_arena::ItemArena;

impl FunctionActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            is_getter: self.is_getter,
            is_setter: self.is_setter,
            actions: self.actions.clone(),
            constants: self.constants.clone(),
            function_name: self.function_name.clone(),
            param_names: self.param_names.clone(),
            reg_names: self.reg_names.clone(),
            calculated_function_name: self.calculated_function_name,
            has_eval: self.has_eval,
            reg_start: self.reg_start,
            variables: self.variables.clone(),
            inner_functions: self.inner_functions.clone(),
            param_positions: self.param_positions.clone(),
            param_registers: self.param_registers.clone(),
        }
    }
}

impl FunctionActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            is_getter: self.is_getter,
            is_setter: self.is_setter,
            actions: self
                .actions
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            constants: self.constants.clone(),
            function_name: self.function_name.clone(),
            param_names: self.param_names.clone(),
            reg_names: self.reg_names.clone(),
            calculated_function_name: self
                .calculated_function_name
                .map(|id| arena.copy_subtree(id)),
            has_eval: self.has_eval,
            reg_start: self.reg_start,
            variables: self
                .variables
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            inner_functions: self
                .inner_functions
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            param_positions: self.param_positions.clone(),
            param_registers: self.param_registers.clone(),
        }
    }
}
