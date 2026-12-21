// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `swf4` field actions other than push/jump/if:
//! `ActionCall`, `ActionGetURL2`, `ActionGotoFrame2`,
//! `ActionSetTarget2` (split of
//! the `swf4` package module for the <400-line layout
//! gate; mapping recorded in the port map).
//!
//! Documented deviations: `execute`, ASM export and
//! FlasmLexer constructors are deferred to later
//! slices (see `action` module doc); `translate`
//! overloads ported in 6e-70. Bit-field reads use the
//! ported `read_ub`;
//! Java's `readUB` for `GetURL2`/`GotoFrame2` consumes
//! one byte total across the fields (bit reader), as
//! does the port.

use std::any::Any;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

/// Call frame (Java `ActionCall`).
#[derive(Debug, Clone)]
pub struct ActionCall {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionCall {
    /// Constructs the action (Java `()` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x9E, 0, UTF8_CHARSET),
        }
    }

    /// Constructs with a read length (Java
    /// `(actionLength, charset)` constructor used by
    /// the reader; the length is recorded, no payload
    /// is read).
    #[must_use]
    pub fn new_with_length(action_length: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x9E, action_length, charset),
        }
    }
}

impl Default for ActionCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionCall {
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

    fn java_to_string(&self) -> String {
        "Call".to_string()
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        let operand = super::translate::pop_required(stack);
        stack.add_to_output(Box::new(crate::flash::action::model::CallActionItem::new(
            super::translate::src_of(self),
            super::translate::line_of(local_data),
            crate::graph::item_arena::clone_id(operand),
        )));
    }
}

pub use super::url::ActionGetURL2;

/// Goto frame level 2 (Java `ActionGotoFrame2`).
#[derive(Debug, Clone)]
pub struct ActionGotoFrame2 {
    /// Shared action state.
    pub base: ActionBase,
    /// Play flag (Java `playFlag`).
    pub play_flag: bool,
    /// Scene-bias flag (Java `sceneBiasFlag`).
    pub scene_bias_flag: bool,
    /// Scene bias (Java `sceneBias`).
    pub scene_bias: i32,
    /// Reserved bits (Java `reserved`).
    pub reserved: i32,
}

impl ActionGotoFrame2 {
    /// Constructs the action (Java `(playFlag,
    /// sceneBiasFlag, sceneBias, charset)` constructor).
    #[must_use]
    pub fn new(play_flag: bool, scene_bias_flag: bool, scene_bias: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x9F, 0, charset),
            play_flag,
            scene_bias_flag,
            scene_bias,
            reserved: 0,
        }
    }

    /// Reads the action (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 6-bit reserved field"
        )]
        let reserved = sis.read_ub(6)? as i32;
        let scene_bias_flag = sis.read_ub(1)? == 1;
        let play_flag = sis.read_ub(1)? == 1;
        let scene_bias = if scene_bias_flag { sis.read_ui16()? } else { 0 };
        Ok(Self {
            base: ActionBase::new(0x9F, action_length, UTF8_CHARSET),
            play_flag,
            scene_bias_flag,
            scene_bias,
            reserved,
        })
    }
}

impl Action for ActionGotoFrame2 {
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
        if self.scene_bias_flag { 3 } else { 1 }
    }

    fn action_stack_pop_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn java_to_string(&self) -> String {
        if self.scene_bias_flag {
            format!(
                "GotoFrame2 {}, {}, {}",
                self.scene_bias_flag, self.play_flag, self.scene_bias
            )
        } else {
            format!("GotoFrame2 {}, {}", self.scene_bias_flag, self.play_flag)
        }
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        let frame = super::translate::pop_required(stack);
        stack.add_to_output(Box::new(
            crate::flash::action::model::GotoFrame2ActionItem::new(
                super::translate::src_of(self),
                super::translate::line_of(local_data),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(frame)),
                self.scene_bias_flag,
                self.play_flag,
                self.scene_bias,
            ),
        ));
    }
}

/// Set target level 2 (Java `ActionSetTarget2`).
#[derive(Debug, Clone)]
pub struct ActionSetTarget2 {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionSetTarget2 {
    /// Constructs the action (Java `(charset)`
    /// constructor).
    #[must_use]
    pub fn new(charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x20, 0, charset),
        }
    }
}

impl Action for ActionSetTarget2 {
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

    fn java_to_string(&self) -> String {
        "SetTarget2".to_string()
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        let operand = super::translate::pop_required(stack);
        stack.add_to_output(Box::new(
            crate::flash::action::model::SetTarget2ActionItem::new(
                super::translate::src_of(self),
                super::translate::line_of(local_data),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    operand,
                )),
            ),
        ));
    }
}
