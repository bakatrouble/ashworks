// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.profile.castlecrashers.ActionToBoolean`
//! (opcode `0x70`, read only under the Castle
//! Crashers profile — see the `castlecrashers` module
//! doc for the reader seam).

use std::any::Any;

use crate::flash::action::action::{Action, ActionBase, UTF8_CHARSET};
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use crate::flash::action::script_value::value_to_ecma_primitive;
use crate::flash::action::skip_next_action::SkipNextAction;
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

/// ToBoolean action (Java `ActionToBoolean`).
#[derive(Debug, Clone)]
pub struct ActionToBoolean {
    /// Shared action state.
    pub base: ActionBase,
}

impl ActionToBoolean {
    /// Constructs the action (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: ActionBase::new(0x70, 0, UTF8_CHARSET),
        }
    }
}

impl Default for ActionToBoolean {
    fn default() -> Self {
        Self::new()
    }
}

impl SkipNextAction for ActionToBoolean {}

impl Action for ActionToBoolean {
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

    fn action_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        1
    }

    fn java_to_string(&self) -> String {
        "CC_ToBoolean".to_string()
    }

    fn action_execute(&self, lda: &mut LocalDataArea) -> bool {
        if lda.stack_is_empty() {
            return false;
        }
        let value = lda.pop();
        let primitive = value_to_ecma_primitive(&value);
        lda.push(ScriptValue::Ecma(ToBooleanActionItem::java_get_result(
            &primitive,
        )));
        true
    }

    fn action_translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        let src = crate::flash::action::swf4::translate::src_of(self);
        let line = crate::flash::action::swf4::translate::line_of(local_data);
        let value = pop_required(stack);
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            ToBooleanActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
            ),
        )));
    }
}
