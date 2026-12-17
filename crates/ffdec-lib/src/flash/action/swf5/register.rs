// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `swf5/ActionReturn.java` and
//! `swf5/ActionStoreRegister.java` (split of the
//! `swf5` package module for the <400-line layout
//! gate; mapping in the port map).
//!
//! Documented deviations: `execute` deferred (see
//! `action` module doc); `translate` overloads ported
//! in 6e-71. `ActionStoreRegister`'s
//! Java `StoreTypeAction` marker (variable-name
//! resolution over stack/pool) lands with the
//! translate slice.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

/// Return (Java `ActionReturn`): pops the value and
/// exits the script.
#[derive(Debug, Clone)]
pub struct ActionReturn {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionReturn {
    /// Constructs the action (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x3E, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionReturn {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_box(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn action_execute(
        &self,
        lda: &mut crate::flash::action::local_data_area::LocalDataArea,
    ) -> bool {
        crate::flash::action::execute::execute_action(self, lda)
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
        "Return".to_string()
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        let value = super::super::swf4::translate::pop_required(stack);
        stack.add_to_output(Box::new(
            crate::flash::action::model::ReturnActionItem::new(
                super::translate::src_of(self),
                super::translate::line_of(local_data),
                value,
            ),
        ));
    }
}

/// Store register (Java `ActionStoreRegister`).
#[derive(Debug, Clone)]
pub struct ActionStoreRegister {
    /// Shared action state.
    pub base: ActionBase,
    /// Register number (Java `registerNumber`).
    pub register_number: i32,
}

impl ActionStoreRegister {
    /// Constructs the action (Java `(registerNumber,
    /// charset)` constructor).
    #[must_use]
    pub fn new(register_number: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x87, 1, charset),
            register_number,
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let register_number = sis.read_ui8()?;
        Ok(Self {
            base: ActionBase::new(0x87, action_length, UTF8_CHARSET),
            register_number,
        })
    }
}

impl Action for ActionStoreRegister {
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

    fn content_bytes_length(&self) -> i32 {
        1
    }

    fn action_stack_pop_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn java_to_string(&self) -> String {
        format!("StoreRegister {}", self.register_number)
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        super::translate::register::store_register(
            self,
            self.register_number,
            local_data,
            stack,
            output,
        );
    }
}
