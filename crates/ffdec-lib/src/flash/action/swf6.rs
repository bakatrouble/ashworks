// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf6/*` (SWF6-era actions):
//! `ActionEnumerate2`, `ActionGreater`, `ActionInstanceOf`,
//! `ActionStrictEquals`, `ActionStringGreater`.
//!
//! Documented deviations: `execute` interpreter bodies
//! are deferred (see `action` module doc); `translate`
//! overloads ported in 6e-71; wire reads are trivial
//! (no fields),
//! stack counts and Java `toString` forms are ported.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::action::{Action, ActionBase, UTF8_CHARSET};

macro_rules! simple_action {
    ($name:ident, $code:expr, $label:expr, $pop:expr, $push:expr, $kind:expr, $doc:expr) => {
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
                _stack: &TranslateStack,
            ) -> i32 {
                $pop
            }

            fn action_stack_push_count(
                &self,
                _local_data: &dyn BaseLocalData,
                _stack: &TranslateStack,
            ) -> i32 {
                $push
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
                crate::flash::action::swf5::translate::translate_simple(
                    $kind, self, local_data, stack, output,
                );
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

simple_action!(
    ActionEnumerate2,
    0x55,
    "Enumerate2",
    1,
    0,
    crate::flash::action::swf5::translate::Kind::Enumerate2,
    "Enumerate2 (Java `ActionEnumerate2`)."
);
simple_action!(
    ActionGreater,
    0x67,
    "Greater",
    2,
    1,
    crate::flash::action::swf5::translate::Kind::BinaryPlain,
    "Greater (Java `ActionGreater`)."
);
simple_action!(
    ActionInstanceOf,
    0x54,
    "InstanceOf",
    2,
    1,
    crate::flash::action::swf5::translate::Kind::BinaryPlain,
    "Instance of (Java `ActionInstanceOf`)."
);
simple_action!(
    ActionStrictEquals,
    0x66,
    "StrictEquals",
    2,
    1,
    crate::flash::action::swf5::translate::Kind::BinaryPlain,
    "Strict equals (Java `ActionStrictEquals`)."
);
simple_action!(
    ActionStringGreater,
    0x68,
    "StringGreater",
    2,
    1,
    crate::flash::action::swf5::translate::Kind::BinaryPlain,
    "String greater (Java `ActionStringGreater`)."
);
