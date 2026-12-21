// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `flash/action/swf4/ActionJump.java` and
//! `ActionIf.java` (split of the `swf4` package module
//! for the <400-line layout limit; mapping recorded in
//! the port map).
//!
//! Documented deviations: `execute`, `translate`,
//! ASM export and FlasmLexer construction are deferred
//! to later slices (see `action` module doc). The Java
//! `getBranches` SEVERE log lines are dropped (no logger
//! port); the returned lists match Java, including
//! `ActionIf` adding the fall-through position twice
//! when the jump target is unresolved.

use std::any::Any;
use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;

use super::super::action::{Action, ActionBase, UTF8_CHARSET};

/// Unconditional jump (Java `ActionJump`).
#[derive(Debug, Clone)]
pub struct ActionJump {
    /// Shared action state.
    pub base: ActionBase,
    offset: i32,
    /// Lexer label once parsed (Java `identifier`,
    /// default null).
    pub identifier: Option<String>,
    /// Loop-break/continue markers (Java `isContinue`).
    pub is_continue: bool,
    /// Loop-break/continue markers (Java `isBreak`).
    pub is_break: bool,
}

impl ActionJump {
    /// Constructs the jump (Java `(offset, charset)`
    /// constructor).
    #[must_use]
    pub fn new(offset: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x99, 2, charset),
            offset,
            identifier: None,
            is_continue: false,
            is_break: false,
        }
    }

    /// Reads the jump (Java `(actionLength, sis)`
    /// constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let offset = sis.read_si16()?;
        Ok(Self {
            base: ActionBase::new(0x99, action_length, UTF8_CHARSET),
            offset,
            identifier: None,
            is_continue: false,
            is_break: false,
        })
    }

    /// Jump offset (Java `getJumpOffset`).
    #[must_use]
    pub fn get_jump_offset(&self) -> i32 {
        self.offset
    }

    /// Sets jump offset (Java `setJumpOffset`).
    pub fn set_jump_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    /// Target address (Java `getTargetAddress`:
    /// address + 5 + offset).
    #[must_use]
    pub fn get_target_address(&self) -> i64 {
        self.base.address + 5 + i64::from(self.offset)
    }
}

impl Action for ActionJump {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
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

    fn content_bytes_length(&self) -> i32 {
        2
    }

    fn action_is_jump(&self) -> bool {
        true
    }

    fn action_get_branches(&self, code: &dyn GraphSource) -> Vec<i32> {
        let target_address = self.get_target_address();
        let mut ofs = code.adr2pos(target_address);
        if ofs == -1 {
            let length = self.get_bytes_length();
            ofs = code.adr2pos(self.base.address + i64::from(length));
        }
        vec![ofs]
    }

    fn get_ref(&self, refs: &mut HashSet<i64>) {
        refs.insert(self.get_target_address());
    }

    fn java_to_string(&self) -> String {
        format!("Jump {}", self.offset)
    }
}

/// Conditional jump (Java `ActionIf`).
#[derive(Debug, Clone)]
pub struct ActionIf {
    /// Shared action state.
    pub base: ActionBase,
    offset: i32,
    /// Lexer label once parsed (Java `identifier`,
    /// default null).
    pub identifier: Option<String>,
    /// Compile-time markers (Java `jumpUsed`, default
    /// true).
    pub jump_used: bool,
    /// Compile-time markers (Java `ignoreUsed`, default
    /// true).
    pub ignore_used: bool,
}

impl ActionIf {
    /// Constructs the conditional jump (Java `(offset,
    /// charset)` constructor).
    #[must_use]
    pub fn new(offset: i32, charset: &str) -> Self {
        Self {
            base: ActionBase::new(0x9D, 2, charset),
            offset,
            identifier: None,
            jump_used: true,
            ignore_used: true,
        }
    }

    /// Reads the conditional jump (Java `(actionLength,
    /// sis)` constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let offset = sis.read_si16()?;
        Ok(Self {
            base: ActionBase::new(0x9D, action_length, UTF8_CHARSET),
            offset,
            identifier: None,
            jump_used: true,
            ignore_used: true,
        })
    }

    /// Jump offset (Java `getJumpOffset`).
    #[must_use]
    pub fn get_jump_offset(&self) -> i32 {
        self.offset
    }

    /// Sets jump offset (Java `setJumpOffset`).
    pub fn set_jump_offset(&mut self, offset: i32) {
        self.offset = offset;
    }

    /// Target address (Java `getTargetAddress`:
    /// address + 5 + offset).
    #[must_use]
    pub fn get_target_address(&self) -> i64 {
        self.base.address + 5 + i64::from(self.offset)
    }
}

impl Action for ActionIf {
    fn action_base(&self) -> &ActionBase {
        &self.base
    }

    fn action_base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    fn clone_action(&self) -> Box<dyn Action> {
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

    fn content_bytes_length(&self) -> i32 {
        2
    }

    fn action_is_branch(&self) -> bool {
        true
    }

    fn action_get_branches(&self, code: &dyn GraphSource) -> Vec<i32> {
        let length = self.get_total_action_length();
        let target_address = self.get_target_address();
        let jmp = code.adr2pos(target_address);
        let after = code.adr2pos(self.base.address + i64::from(length));
        let mut ret = Vec::new();
        if jmp == -1 {
            // Java logs SEVERE and adds `after` here,
            // then unconditionally adds it again below
            // (preserved as written).
            ret.push(after);
        } else {
            ret.push(jmp);
        }
        ret.push(after);
        ret
    }

    fn get_ref(&self, refs: &mut HashSet<i64>) {
        refs.insert(self.get_target_address());
    }

    fn java_to_string(&self) -> String {
        format!("ActionIf {}", self.offset)
    }
}
