// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf6/*` (SWF6-era actions):
//! `ActionEnumerate2`, `ActionGreater`, `ActionInstanceOf`,
//! `ActionStrictEquals`, `ActionStringGreater`.
//!
//! Documented deviations: `execute` interpreter bodies
//! and per-subclass `translate` long overloads (model
//! items) are deferred to later slices (see `action`
//! module doc); wire reads are trivial (no fields),
//! stack counts and Java `toString` forms are ported.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::translate_stack::TranslateStack;

use super::action::{Action, ActionBase, UTF8_CHARSET};

macro_rules! simple_action {
    ($name:ident, $code:expr, $label:expr, $pop:expr, $push:expr, $doc:expr) => {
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
        }
    };
}

simple_action!(
    ActionEnumerate2,
    0x55,
    "Enumerate2",
    1,
    0,
    "Enumerate2 (Java `ActionEnumerate2`)."
);
simple_action!(
    ActionGreater,
    0x67,
    "Greater",
    2,
    1,
    "Greater (Java `ActionGreater`)."
);
simple_action!(
    ActionInstanceOf,
    0x54,
    "InstanceOf",
    2,
    1,
    "Instance of (Java `ActionInstanceOf`)."
);
simple_action!(
    ActionStrictEquals,
    0x66,
    "StrictEquals",
    2,
    1,
    "Strict equals (Java `ActionStrictEquals`)."
);
simple_action!(
    ActionStringGreater,
    0x68,
    "StringGreater",
    2,
    1,
    "String greater (Java `ActionStringGreater`)."
);
