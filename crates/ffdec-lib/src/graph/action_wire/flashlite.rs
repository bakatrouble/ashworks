// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/flashlite/*`:
//! `ActionFSCommand2`, `ActionStrictMode`.
//!
//! Documented deviations: `execute` is deferred (see
//! `action` module doc); `translate` overloads ported
//! in 6e-71.

use std::any::Any;

use crate::end_of_stream_exception::EndOfStreamException;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;
use crate::swf_input_stream::SwfInputStream;

use crate::graph::action::{Action, ActionBase, UTF8_CHARSET};
use crate::graph::action_model::StrictModeActionItem;
use crate::graph::action_wire::swf5::translate::calls::fscommand2;
use crate::graph::action_wire::swf5::translate::line_of;
use crate::graph::action_wire::swf5::translate::src_of;
use crate::graph::item_arena::alloc_current;

/// FSCommand2 (Java `ActionFSCommand2`): argument count
/// is read off the top of stack at count time.
#[derive(Debug, Clone)]
pub struct ActionFSCommand2 {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionFSCommand2 {
    /// Constructs the action (Java `(charset)`
    /// constructor).
    #[must_use]
    pub fn new(charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x2D, 0, charset),
        }
    }
}

impl Action for ActionFSCommand2 {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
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
        // Java: result = 2; if (!stack.isEmpty())
        // result += stack.peek_rc().getAsLong().
        let mut result: i64 = 2;
        if !stack.is_empty()
            && let Some(top) = stack.peek_ref_rc()
        {
            result += top.get_as_long();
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
        "FSCommand2".to_string()
    }
    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        fscommand2(self, local_data, stack, output);
    }
}

/// Strict mode (Java `ActionStrictMode`).
#[derive(Debug, Clone)]
pub struct ActionStrictMode {
    /// Shared action state.
    pub base: ActionBase,
    /// Mode byte (Java `mode`).
    pub mode: i32,
}

impl ActionStrictMode {
    /// Constructs the action (Java `(mode)` constructor).
    #[must_use]
    pub fn new(mode: i32) -> Self {
        Self {
            base: ActionBase::new(0x89, 1, UTF8_CHARSET),
            mode,
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let mode = sis.read_ui8()?;
        Ok(Self {
            base: ActionBase::new(0x89, action_length, UTF8_CHARSET),
            mode,
        })
    }
}

impl Action for ActionStrictMode {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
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

    fn java_to_string(&self) -> String {
        format!("StrictMode {}", self.mode)
    }
    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        _stack: &mut TranslateStack,
        output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        if self.mode == 1 {
            output.push(alloc_current(Box::new(StrictModeActionItem::new(
                src_of(self),
                line_of(local_data),
                self.mode,
            ))));
        }
    }
}
