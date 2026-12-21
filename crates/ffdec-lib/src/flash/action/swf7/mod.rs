// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/action/swf7/*` (SWF7-era
//! actions). Split for the <400-line layout limit
//! (mapping recorded in the port map): no-field and
//! dynamic-count actions live here, the field/container
//! actions (`ActionDefineFunction2`, `ActionTry`) in
//! `field`.
//!
//! Documented deviations: `execute` interpreter bodies
//! are deferred (see `action` module doc); `translate`
//! overloads ported in 6e-71 (DefineFunction2/Try
//! container translates deferred with ActionGraph).

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::action::{Action, ActionBase, UTF8_CHARSET};

pub mod field;
pub mod try_action;
pub mod try_catch_parse;

pub use field::ActionDefineFunction2;
pub use try_action::ActionTry;

/// Cast operator (Java `ActionCastOp`).
#[derive(Debug, Clone)]
pub struct ActionCastOp {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionCastOp {
    /// Constructs the action (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x2B, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionCastOp {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionCastOp {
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
        2
    }

    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn java_to_string(&self) -> String {
        "CastOp".to_string()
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
            crate::flash::action::swf5::translate::Kind::CastOp,
            self,
            local_data,
            stack,
            output,
        );
    }
}

/// Throw (Java `ActionThrow`): pops the thrown value
/// and exits.
#[derive(Debug, Clone)]
pub struct ActionThrow {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionThrow {
    /// Constructs the action (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x2A, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionThrow {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionThrow {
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
        1
    }

    fn action_is_exit(&self) -> bool {
        true
    }

    fn java_to_string(&self) -> String {
        "Throw".to_string()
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
            crate::flash::action::swf5::translate::Kind::Throw,
            self,
            local_data,
            stack,
            output,
        );
    }
}

/// Extends (Java `ActionExtends`).
#[derive(Debug, Clone)]
pub struct ActionExtends {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionExtends {
    /// Constructs the action (Java `(charset)`
    /// constructor).
    #[must_use]
    pub fn new(charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x69, 0, charset),
        }
    }
}

impl Action for ActionExtends {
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
        2
    }

    fn java_to_string(&self) -> String {
        "Extends".to_string()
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
            crate::flash::action::swf5::translate::Kind::Extends,
            self,
            local_data,
            stack,
            output,
        );
    }
}

/// Implements operator (Java `ActionImplementsOp`):
/// interface count is read off the stack at count time.
#[derive(Debug, Clone)]
pub struct ActionImplementsOp {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionImplementsOp {
    /// Constructs the action (Java `(charset)`
    /// constructor).
    #[must_use]
    pub fn new(charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x2C, 0, charset),
        }
    }
}

impl Action for ActionImplementsOp {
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
        // Java: result = 2; if (stack.size() >= 2)
        // result += stack.peek_rc(2).getAsLong().
        let mut result: i64 = 2;
        if stack.size() >= 2
            && let Some(item) = stack.peek_from_top_ref_rc(2)
        {
            result += item.get_as_long();
        }
        i32::try_from(result).unwrap_or(i32::MAX)
    }

    fn java_to_string(&self) -> String {
        "ImplementsOp".to_string()
    }
    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        crate::flash::action::swf5::translate::calls::implements_op(
            self, local_data, stack, output,
        );
    }
}
