// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/special/*`: `ActionEnd`,
//! `ActionNop`, `ActionUnknown`, `ActionDeobfuscateJump`,
//! `ActionDeobfuscatePop` and the `ActionStore` interface.
//!
//! Documented deviations:
//! - `execute`/`translate` long-overload bodies are
//!   deferred with the action-model slices (the trait
//!   default no-op `action_translate` applies), except
//!   `ActionDeobfuscatePop.execute`-adjacent short
//!   `translate` (Java override), which is ported.
//! - FlasmLexer constructors are deferred (ASM text
//!   parsing lands with the `flash/action/parser/pcode`
//!   port, which also blocks `GraphSourceItemContainer`).
//! - `ActionDeobfuscateJump(offset, charset)` passes the
//!   literal `2` to `super(...)` upstream (the `offset`
//!   parameter is ignored); preserved as written.

use std::any::Any;
use std::collections::HashSet;
use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::action::{Action, ActionBase, UTF8_CHARSET};
use crate::flash::action::execute::execute_action;
use crate::flash::action::swf4::ActionJump;
use crate::graph::local_data_area::LocalDataArea;

/// End action (Java `ActionEnd`): appended by the reader
/// as the list terminator; ignored and an exit.
#[derive(Debug, Clone)]
pub struct ActionEnd {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionEnd {
    /// Constructs the end action (Java constructor:
    /// code 0, length 0, UTF-8, ignored).
    #[must_use]
    pub fn new() -> Self {
        let base = ActionBase::new(0, 0, UTF8_CHARSET);
        base.set_ignored(true);
        Self { base }
    }
}

impl Default for ActionEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionEnd {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
        Box::new(self.clone())
    }

    fn action_execute(&self, lda: &mut LocalDataArea) -> bool {
        execute_action(self, lda)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn action_is_exit(&self) -> bool {
        true
    }

    fn java_to_string(&self) -> String {
        "End".to_string()
    }
}

/// Nop action (Java `ActionNop`, code -1).
#[derive(Debug, Clone)]
pub struct ActionNop {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionNop {
    /// Constructs a nop (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self::with_code(-1, UTF8_CHARSET)
    }

    /// Constructs with an explicit code (Java protected
    /// `(actionCode, charset)` constructor, used by
    /// subclasses).
    #[must_use]
    pub fn with_code(action_code: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(action_code, 0, charset),
        }
    }
}

impl Default for ActionNop {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionNop {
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

    fn java_to_string(&self) -> String {
        "Nop".to_string()
    }
}

/// Unknown action (Java `ActionUnknown`): carries the
/// raw payload bytes for codes the reader does not know.
#[derive(Debug, Clone)]
pub struct ActionUnknown {
    /// Shared action state.
    pub base: ActionBase,
    /// Raw payload (Java `unknownData`).
    pub unknown_data: ByteArrayRange,
}

impl ActionUnknown {
    /// Constructs with a zero-filled payload (Java
    /// `(actionCode, actionLength, charset)` constructor;
    /// a negative length clamps to 0 where Java would
    /// throw `NegativeArraySizeException`).
    #[must_use]
    pub fn new(action_code: i32, action_length: i32, charset: &str) -> Self {
        let length = usize::try_from(action_length).unwrap_or(0);
        Self {
            base: ActionBase::new(action_code, action_length, charset),
            unknown_data: ByteArrayRange::new(Arc::from(vec![0u8; length])),
        }
    }

    /// Constructs by reading the payload (Java
    /// `(actionCode, actionLength, sis, charset)`
    /// constructor).
    pub fn from_stream(
        action_code: i32,
        action_length: i32,
        sis: &mut SwfInputStream<'_>,
        charset: &str,
    ) -> Result<Self, EndOfStreamException> {
        let bytes = sis.read_bytes_ex(i64::from(action_length))?;
        Ok(Self {
            base: ActionBase::new(action_code, action_length, charset),
            unknown_data: ByteArrayRange::new(Arc::from(bytes)),
        })
    }
}

impl Action for ActionUnknown {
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
        self.unknown_data.get_length()
    }
}

/// Deobfuscate-jump marker (Java `ActionDeobfuscateJump`
/// extends `ActionJump`; the ported `offset` parameter is
/// ignored upstream, see the module doc).
#[derive(Debug, Clone)]
pub struct ActionDeobfuscateJump {
    /// Jump state (Java superclass fields).
    pub jump: ActionJump,
}

impl ActionDeobfuscateJump {
    /// Constructs the marker (Java `(offset, charset)`
    /// constructor: `super(2, charset)` as written).
    #[must_use]
    pub fn new(_offset: i32, charset: &str) -> Self {
        Self {
            jump: ActionJump::new(2, charset),
        }
    }

    /// Jump offset (Java `getJumpOffset`).
    #[must_use]
    pub fn get_jump_offset(&self) -> i32 {
        self.jump.get_jump_offset()
    }
}

impl Action for ActionDeobfuscateJump {
    fn action_base(&self) -> &ActionBase {
        self.jump.action_base()
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        self.jump.action_base_mut()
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
        self.jump.content_bytes_length()
    }

    fn action_is_jump(&self) -> bool {
        true
    }

    fn action_get_branches(&self, code: &dyn GraphSource) -> Vec<i32> {
        self.jump.action_get_branches(code)
    }

    fn get_ref(&self, refs: &mut HashSet<i64>) {
        self.jump.get_ref(refs);
    }

    fn java_to_string(&self) -> String {
        format!("FFDec_DeobfuscateJump {}", self.jump.get_jump_offset())
    }
}

/// Deobfuscate-pop marker (Java `ActionDeobfuscatePop`
/// extends `ActionPop`): pops without emitting.
#[derive(Debug, Clone)]
pub struct ActionDeobfuscatePop {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionDeobfuscatePop {
    /// Constructs the marker (Java constructor: code
    /// 0x17 via `ActionPop`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x17, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionDeobfuscatePop {
    fn default() -> Self {
        Self::new()
    }
}

impl Action for ActionDeobfuscatePop {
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
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn action_is_deobfuscate_pop(&self) -> bool {
        true
    }

    fn action_translate(
        &self,
        _local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        if stack.is_empty() {
            return;
        }
        let _ = stack.pop();
    }

    fn java_to_string(&self) -> String {
        "FFDec_DeobfuscatePop".to_string()
    }
}

/// Store interface (Java `ActionStore`): the action
/// stores the following `skip_count` actions, filled by
/// the reader after the walk (deferred with the full
/// jump-queue reader; see `reader` module doc).
pub trait ActionStore {
    /// Number of stored actions (Java `getStoreSize`).
    fn get_store_size(&self) -> i32;

    /// Sets the stored actions (Java `setStore`).
    fn set_store(&mut self, store: Vec<Box<dyn Action>>);
}
