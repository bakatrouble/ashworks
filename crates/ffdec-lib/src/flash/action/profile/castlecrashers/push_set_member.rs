// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.profile.castlecrashers.ActionPushSetMember`
//! (opcode `0xA3`, read only under the Castle
//! Crashers profile — see the `castlecrashers` module
//! doc for the reader seam; the `FlasmLexer`
//! constructor is deferred with the pcode parser).
//!
//! Documented deviation: `execute` composes the
//! push and then the `ActionSetMember.execute` body
//! directly (member assignment gated on the object
//! cell, exactly like the Java `instanceof` check),
//! because the `ActionSetMember.execute` body itself
//! is not yet ported (non-whitelist execute bodies
//! deferred in 6e-81).

use crate::flash::action::swf5::translate::vars::{HandleSetMemberInputs, HandleSetMemberOutputs};
use std::any::Any;

use crate::flash::action::action::{Action, ActionBase, UTF8_CHARSET};
use crate::flash::action::constant_pool_aware_action::ConstantPoolAwareAction;
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::script_value::value_set_member;
use crate::flash::action::skip_next_action::SkipNextAction;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::action::swf5::translate::vars::handle_set_member;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::{direct_value, read_value, value_content_length, value_to_string};
use crate::flash::action::swf4::translate::line_of;
use crate::flash::action::swf4::translate::src_of;
use crate::graph::item_arena::alloc_current;

/// PushSetMember action (Java `ActionPushSetMember`).
#[derive(Debug, Clone)]
pub struct ActionPushSetMember {
    /// Shared action state.
    pub base: ActionBase,
    /// Member name value (Java `memberName`; `None` =
    /// Java `null`).
    pub member_name: Option<PushValue>,
    /// Assigned value (Java `value`; `None` = Java
    /// `null`).
    pub value: Option<PushValue>,
    /// Constant pool strings (Java `constantPool`).
    pub constant_pool: Option<Vec<String>>,
}

impl ActionPushSetMember {
    /// Constructs the action without a pool.
    #[must_use]
    pub fn new(member_name: Option<PushValue>, value: Option<PushValue>) -> Self {
        Self {
            base: ActionBase::new(0xA3, 0, UTF8_CHARSET),
            member_name,
            value,
            constant_pool: None,
        }
    }

    /// Constructs the action with a pool.
    #[must_use]
    pub fn new_with_pool(
        member_name: Option<PushValue>,
        value: Option<PushValue>,
        constant_pool: Vec<String>,
    ) -> Self {
        Self {
            base: ActionBase::new(0xA3, 0, UTF8_CHARSET),
            member_name,
            value,
            constant_pool: Some(constant_pool),
        }
    }

    /// Reads the action (Java `(actionLength, sis,
    /// charset)` constructor).
    pub fn from_stream(
        sis: &mut SwfInputStream<'_>,
        action_length: i32,
    ) -> Result<Self, EndOfStreamException> {
        let member_name = read_value(sis)?;
        let value = read_value(sis)?;
        Ok(Self {
            base: ActionBase::new(0xA3, action_length, UTF8_CHARSET),
            member_name,
            value,
            constant_pool: None,
        })
    }
}

impl SkipNextAction for ActionPushSetMember {}

impl ConstantPoolAwareAction for ActionPushSetMember {
    fn set_constant_pool(&mut self, constant_pool: Vec<String>) {
        self.constant_pool = Some(constant_pool);
    }

    fn get_constant_pool(&self) -> Option<&[String]> {
        self.constant_pool.as_deref()
    }
}

impl Action for ActionPushSetMember {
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
        value_content_length(self.member_name.as_ref()) + value_content_length(self.value.as_ref())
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
        0
    }

    fn java_to_string(&self) -> String {
        format!(
            "CC_PushSetMember {}, {}",
            value_to_string(self.member_name.as_ref(), self.constant_pool.as_deref()),
            value_to_string(self.value.as_ref(), self.constant_pool.as_deref())
        )
    }

    fn action_execute(&self, lda: &mut LocalDataArea) -> bool {
        if !lda.stack_has_min_size(1) {
            return false;
        }
        let push = ActionPush {
            base: ActionBase::new(
                0x96,
                value_content_length(self.member_name.as_ref())
                    + value_content_length(self.value.as_ref()),
                &self.base.charset,
            ),
            values: std::rc::Rc::from(vec![
                self.member_name.clone().unwrap_or(PushValue::Undefined),
                self.value.clone().unwrap_or(PushValue::Undefined),
            ]),
            replacement: None,
            constant_pool: self.constant_pool.clone().map(std::rc::Rc::from),
        };
        let _ = push.action_execute(lda);
        // Java ActionSetMember.execute body (see the
        // module doc deviation).
        let value = lda.pop();
        let member_name = lda.pop_as_string();
        let obj = lda.pop();
        if matches!(obj, ScriptValue::Object(_)) {
            value_set_member(&obj, &member_name, value);
        }
        true
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        let src = src_of(self);
        let line = line_of(local_data);
        let member_item = direct_value(
            src.as_ref(),
            line.as_ref(),
            self.member_name.as_ref(),
            self.constant_pool.as_deref(),
        );
        let value_item = direct_value(
            src.as_ref(),
            line.as_ref(),
            self.value.as_ref(),
            self.constant_pool.as_deref(),
        );
        let object = pop_required(stack);
        stack.finish_block(output);
        stack.allow_swap(output);
        stack.move_to_stack(output);
        handle_set_member(
            stack,
            &HandleSetMemberInputs {
                setter: false,
                value: alloc_current(Box::new(value_item)),
                member_name: alloc_current(Box::new(member_item)),
                object,
                src: &src,
                line: &line,
            },
            &mut HandleSetMemberOutputs { local_data, output },
        );
    }
}
