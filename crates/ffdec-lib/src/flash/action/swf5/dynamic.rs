// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the SWF5 actions whose Java
//! `getStackPopCount` reads the argument count off the
//! stack: `ActionCallFunction`, `ActionCallMethod`,
//! `ActionInitArray`, `ActionInitObject`,
//! `ActionNewMethod`, `ActionNewObject` (split of the
//! `swf5` package module; mapping in the port map).
//!
//! Documented deviations: `execute` is deferred (see
//! `action` module doc); `translate` overloads ported
//! in 6e-71. Java `stack.peek_rc(n).getAsLong()`
//! ports through the stack's `&self` peek helpers and
//! the `GraphTargetItem::get_as_long` default (0 until
//! direct-value items land with the model slice);
//! oversized counts saturate to `i32::MAX` where Java
//! would wrap in `int` arithmetic.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

macro_rules! dynamic_action {
    ($name:ident, $code:expr, $label:expr, $base_pop:expr, top, $mult:expr, $translate:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            /// Shared action state.
            pub base: ActionBase,
        }

        impl $name {
            /// Constructs the action (Java constructor).
            #[must_use]
            pub fn new() -> Self {
                Self {
                    base: ActionBase::new($code, 0, UTF8_CHARSET),
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Action for $name {
            fn action_base(&self) -> &ActionBase {
                &self.base
            }

            fn action_base_mut(&mut self) -> &mut ActionBase {
                &mut self.base
            }

            fn clone_box(&self) -> Box<dyn Action> {
                Box::new(self.clone())
            }

            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn action_stack_pop_count(
                &self,
                _local_data: &dyn BaseLocalData,
                stack: &TranslateStack,
            ) -> i32 {
                // Java: result = BASE; if (!stack.isEmpty())
                // result += MULT * stack.peek_rc().getAsLong().
                let mut result: i64 = $base_pop;
                if !stack.is_empty()
                    && let Some(top) = stack.peek_ref_rc()
                {
                    result += $mult * top.get_as_long();
                }
                i32::try_from(result).unwrap_or(i32::MAX)
            }

            fn action_stack_push_count(
                &self,
                _local_data: &dyn BaseLocalData,
                _stack: &TranslateStack,
            ) -> i32 {
                1
            }

            fn java_to_string(&self) -> String {
                $label.to_string()
            }

            fn action_translate(
                &self,
                local_data: &mut dyn BaseLocalData,
                stack: &mut TranslateStack,
                output: &mut Vec<Box<dyn GraphTargetItem>>,
                _static_operation: i32,
                _path: &str,
            ) {
                ($translate)(self, local_data, stack, output);
            }

            fn action_execute(
                &self,
                lda: &mut crate::flash::action::local_data_area::LocalDataArea,
            ) -> bool {
                crate::flash::action::execute::execute_action(self, lda)
            }
        }
    };
    ($name:ident, $code:expr, $label:expr, $base_pop:expr, depth $depth:expr, $mult:expr, $translate:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            /// Shared action state.
            pub base: ActionBase,
        }

        impl $name {
            /// Constructs the action (Java constructor).
            #[must_use]
            pub fn new() -> Self {
                Self {
                    base: ActionBase::new($code, 0, UTF8_CHARSET),
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Action for $name {
            fn action_base(&self) -> &ActionBase {
                &self.base
            }

            fn action_base_mut(&mut self) -> &mut ActionBase {
                &mut self.base
            }

            fn clone_box(&self) -> Box<dyn Action> {
                Box::new(self.clone())
            }

            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn action_stack_pop_count(
                &self,
                _local_data: &dyn BaseLocalData,
                stack: &TranslateStack,
            ) -> i32 {
                // Java: result = BASE; if (stack.size() >= D)
                // result += MULT * stack.peek_rc(D).getAsLong().
                let mut result: i64 = $base_pop;
                if stack.size() >= $depth
                    && let Some(item) = stack.peek_from_top_ref_rc($depth)
                {
                    result += $mult * item.get_as_long();
                }
                i32::try_from(result).unwrap_or(i32::MAX)
            }

            fn action_stack_push_count(
                &self,
                _local_data: &dyn BaseLocalData,
                _stack: &TranslateStack,
            ) -> i32 {
                1
            }

            fn java_to_string(&self) -> String {
                $label.to_string()
            }

            fn action_translate(
                &self,
                local_data: &mut dyn BaseLocalData,
                stack: &mut TranslateStack,
                output: &mut Vec<Box<dyn GraphTargetItem>>,
                _static_operation: i32,
                _path: &str,
            ) {
                ($translate)(self, local_data, stack, output);
            }

            fn action_execute(
                &self,
                lda: &mut crate::flash::action::local_data_area::LocalDataArea,
            ) -> bool {
                crate::flash::action::execute::execute_action(self, lda)
            }
        }
    };
}

dynamic_action!(
    ActionCallFunction,
    0x3D,
    "CallFunction",
    2,
    depth 2,
    1,
    super::translate::calls::call_function,
    "Call function (Java `ActionCallFunction`)."
);
dynamic_action!(
    ActionCallMethod,
    0x52,
    "CallMethod",
    3,
    depth 3,
    1,
    super::translate::calls::call_method,
    "Call method (Java `ActionCallMethod`)."
);
dynamic_action!(
    ActionInitArray,
    0x42,
    "InitArray",
    1,
    top,
    1,
    super::translate::calls::init_array,
    "Init array (Java `ActionInitArray`)."
);
dynamic_action!(
    ActionInitObject,
    0x43,
    "InitObject",
    1,
    top,
    2,
    super::translate::calls::init_object,
    "Init object (Java `ActionInitObject`)."
);
dynamic_action!(
    ActionNewMethod,
    0x53,
    "NewMethod",
    3,
    depth 3,
    1,
    super::translate::calls::new_method,
    "New method (Java `ActionNewMethod`)."
);
dynamic_action!(
    ActionNewObject,
    0x40,
    "NewObject",
    2,
    depth 2,
    1,
    super::translate::calls::new_object,
    "New object (Java `ActionNewObject`)."
);
