// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.profile.castlecrashers.ActionPushDefineLocal`
//! (opcode `0xA4`, read only under the Castle
//! Crashers profile — see the `castlecrashers` module
//! doc for the reader seam; the `FlasmLexer`
//! constructor is deferred with the pcode parser).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action::{Action, ActionBase, UTF8_CHARSET};
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::constant_pool_aware_action::ConstantPoolAwareAction;
use crate::flash::action::local_data_area::LocalDataArea;
use crate::flash::action::model::DefineLocalActionItem;
use crate::flash::action::skip_next_action::SkipNextAction;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::action::swf5::ActionDefineLocal;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::{
    direct_value, execute_push_then, name_to_string, read_name, read_value, value_content_length,
    value_to_string,
};

/// PushDefineLocal action (Java
/// `ActionPushDefineLocal`).
#[derive(Debug, Clone)]
pub struct ActionPushDefineLocal {
    /// Shared action state.
    pub base: ActionBase,
    /// Variable name (Java `name`: string or constant
    /// index).
    pub name: PushValue,
    /// Defined value (Java `value`; `None` = Java
    /// `null`).
    pub value: Option<PushValue>,
    /// Constant pool strings (Java `constantPool`).
    pub constant_pool: Option<Vec<String>>,
}

impl ActionPushDefineLocal {
    /// Constructs the action without a pool.
    #[must_use]
    pub fn new(name: PushValue, value: Option<PushValue>) -> Self {
        Self {
            base: ActionBase::new(0xA4, 0, UTF8_CHARSET),
            name,
            value,
            constant_pool: None,
        }
    }

    /// Constructs the action with a pool.
    #[must_use]
    pub fn new_with_pool(
        name: PushValue,
        value: Option<PushValue>,
        constant_pool: Vec<String>,
    ) -> Self {
        Self {
            base: ActionBase::new(0xA4, 0, UTF8_CHARSET),
            name,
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
        let name = read_name(sis)?;
        let value = read_value(sis)?;
        Ok(Self {
            base: ActionBase::new(0xA4, action_length, UTF8_CHARSET),
            name,
            value,
            constant_pool: None,
        })
    }
}

impl SkipNextAction for ActionPushDefineLocal {}

impl ConstantPoolAwareAction for ActionPushDefineLocal {
    fn set_constant_pool(&mut self, constant_pool: Vec<String>) {
        self.constant_pool = Some(constant_pool);
    }

    fn get_constant_pool(&self) -> Option<&[String]> {
        self.constant_pool.as_deref()
    }
}

impl Action for ActionPushDefineLocal {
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
        self.name.content_bytes_length() + value_content_length(self.value.as_ref())
    }

    fn java_to_string(&self) -> String {
        format!(
            "CC_PushDefineLocal {}, {}",
            name_to_string(&self.name, self.constant_pool.as_deref()),
            value_to_string(self.value.as_ref(), self.constant_pool.as_deref())
        )
    }

    fn action_execute(&self, lda: &mut LocalDataArea) -> bool {
        execute_push_then(
            vec![
                self.name.clone(),
                self.value.clone().unwrap_or(PushValue::Undefined),
            ],
            self.constant_pool.as_deref(),
            &self.base.charset,
            lda,
            &ActionDefineLocal::new(),
        )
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
        let value_item = direct_value(
            src.as_ref(),
            line.as_ref(),
            self.value.as_ref(),
            self.constant_pool.as_deref(),
        );
        let name_item = direct_value(
            src.as_ref(),
            line.as_ref(),
            Some(&self.name),
            self.constant_pool.as_deref(),
        );
        // Java checks `name instanceof DirectValueActionItem`
        // on the raw name Object (never true for a String /
        // ConstantIndex), so the result-string path always
        // runs upstream; ported as written.
        let name_str = name_item
            .get_result()
            .unwrap_or(EcmaValue::Undefined)
            .to_string_value();
        if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
            ld.variables.borrow_mut().insert(
                name_str,
                crate::graph::item_arena::alloc_current(Box::new(value_item.arena_copy())),
            );
        }
        stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
            DefineLocalActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(Box::new(name_item)),
                Some(crate::graph::item_arena::alloc_current(Box::new(
                    value_item,
                ))),
            ),
        )));
    }
}
