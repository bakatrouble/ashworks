// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.profile.castlecrashers.ActionPushGetVariable`
//! (opcode `0xA0`, read only under the Castle
//! Crashers profile — see the `castlecrashers` module
//! doc for the reader seam; the `FlasmLexer`
//! constructor is deferred with the pcode lane).

use std::any::Any;

use crate::flash::action::action::{Action, ActionBase, UTF8_CHARSET};
use crate::flash::action::constant_pool_aware_action::ConstantPoolAwareAction;
use crate::flash::action::local_data_area::LocalDataArea;
use crate::flash::action::skip_next_action::SkipNextAction;
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::{
    direct_value, execute_push_then, name_to_string, read_name, translate_get_variable_named,
};

/// PushGetVariable action (Java
/// `ActionPushGetVariable`).
#[derive(Debug, Clone)]
pub struct ActionPushGetVariable {
    /// Shared action state.
    pub base: ActionBase,
    /// Variable name (Java `name`: string or constant
    /// index).
    pub name: PushValue,
    /// Constant pool strings (Java `constantPool`).
    pub constant_pool: Option<Vec<String>>,
}

impl ActionPushGetVariable {
    /// Constructs the action without a pool (Java
    /// stream constructor over a hand-built name).
    #[must_use]
    pub fn new(name: PushValue) -> Self {
        Self {
            base: ActionBase::new(0xA0, 0, UTF8_CHARSET),
            name,
            constant_pool: None,
        }
    }

    /// Constructs the action with a pool.
    #[must_use]
    pub fn new_with_pool(name: PushValue, constant_pool: Vec<String>) -> Self {
        Self {
            base: ActionBase::new(0xA0, 0, UTF8_CHARSET),
            name,
            constant_pool: Some(constant_pool),
        }
    }

    /// Reads the action (Java `(actionLength, sis,
    /// charset)` constructor; the charset parameter is
    /// ignored upstream in favor of the UTF-8 name).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let name = read_name(sis)?;
        Ok(Self {
            base: ActionBase::new(0xA0, action_length, UTF8_CHARSET),
            name,
            constant_pool: None,
        })
    }
}

impl SkipNextAction for ActionPushGetVariable {}

impl ConstantPoolAwareAction for ActionPushGetVariable {
    fn set_constant_pool(&mut self, constant_pool: Vec<String>) {
        self.constant_pool = Some(constant_pool);
    }

    fn get_constant_pool(&self) -> Option<&[String]> {
        self.constant_pool.as_deref()
    }
}

impl Action for ActionPushGetVariable {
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
        self.name.content_bytes_length()
    }

    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn java_to_string(&self) -> String {
        format!(
            "CC_PushGetVariable {}",
            name_to_string(&self.name, self.constant_pool.as_deref())
        )
    }

    fn action_execute(&self, lda: &mut LocalDataArea) -> bool {
        execute_push_then(
            vec![self.name.clone()],
            self.constant_pool.as_deref(),
            &self.base.charset,
            lda,
            &ActionGetVariable::new(),
        )
    }

    #[allow(clippy::too_many_arguments, reason = "mirrors the Java statics")]
    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<Box<dyn GraphTargetItem>>,
        _static_operation: i32,
        _path: &str,
    ) {
        let src = crate::flash::action::swf4::translate::src_of(self);
        let line = crate::flash::action::swf4::translate::line_of(local_data);
        let name_item = direct_value(
            src.as_ref(),
            line.as_ref(),
            Some(&self.name),
            self.constant_pool.as_deref(),
        );
        translate_get_variable_named(src.as_ref(), line.as_ref(), &name_item, local_data, stack);
    }
}
