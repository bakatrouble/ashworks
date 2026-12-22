// SPDX-License-Identifier: LGPL-3.0-or-later
//! Manual `Clone` for `FunctionActionItem` (split of
//! `function_action_item.rs` for the layout limit).

use super::FunctionActionItem;

impl Clone for FunctionActionItem {
    fn clone(&self) -> Self {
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
