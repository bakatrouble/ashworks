// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dynamic-argument SWF5+ translations (call/new/
//! init-family, ImplementsOp, FSCommand2) plus
//! `popLong`-driven argument collection.

use crate::action::Action;
use crate::action_local_data::ActionLocalData;
use crate::action_model::direct_value_action_item::DirectValueActionItem;
use crate::action_model::{
    CallFunctionActionItem, CallMethodActionItem, FSCommand2ActionItem, GetMemberActionItem,
    ImplementsOpActionItem, InitArrayActionItem, InitObjectActionItem, NewMethodActionItem,
    NewObjectActionItem,
};
use crate::action_wire::swf4::translate::pop_required;
use crate::action_wire::swf5::translate::vars::{HandleSetMemberInputs, HandleSetMemberOutputs};
use crate::base_local_data::BaseLocalData;
use crate::item_arena::ItemId;
use crate::model::local_data::{RenderState, SharedContext};
use crate::translate_stack::TranslateStack;

use super::vars::handle_set_member;
use super::{line_of, pop_initializer_argument, pop_long, src_of};
use crate::action_model::action_item::to_string_no_quotes;
use crate::action_wire::swf4::push::PushValue;
use crate::item_arena::alloc_current;
use crate::unit_arena::must_rc;

fn pop_argument_items(stack: &mut TranslateStack, count: i64) -> Vec<ItemId> {
    let mut args = Vec::new();
    let mut remaining = count;
    let mut fallbacks: i64 = 0;
    while remaining > 0 {
        let (item, fallback) = stack.pop_required_fallback();
        args.push(item);
        if fallback {
            fallbacks += 1;
            if fallbacks > super::MAX_UNKNOWN_ARGUMENTS {
                break;
            }
        }
        remaining -= 1;
    }
    args
}

fn pop_init_argument_items(
    stack: &mut TranslateStack,
    count: i64,
    action_name: &str,
) -> Vec<ItemId> {
    let mut args = Vec::new();
    let mut remaining = count;
    while remaining > 0 {
        args.push(pop_initializer_argument(stack, count, action_name));
        remaining -= 1;
    }
    args
}

/// Java `ActionCallFunction.translate`.
pub fn call_function(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    let function_name = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_argument_items(stack, num_args);
    let mut item = CallFunctionActionItem::new(src, line, function_name, args);
    let key = to_string_no_quotes(
        &must_rc(function_name),
        &SharedContext::empty(),
        &RenderState::new(),
    );
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        item.calculated_function = ld.functions.borrow().get(&key).copied();
    }
    stack.push(alloc_current(Box::new(item)));
}

/// Java `ActionCallMethod.translate` (with the
/// `__get__`/`__set__` accessor forms).
pub fn call_method(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    let method_name = pop_required(stack);
    let script_object = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_argument_items(stack, num_args);
    if let Some(direct) = must_rc(method_name).as_item::<DirectValueActionItem>()
        && direct.is_string()
        && let Some(method_text) = direct.get_as_string()
    {
        if let Some(var_name) = method_text.strip_prefix("__get__")
            && args.is_empty()
        {
            let mut member = GetMemberActionItem::new(
                src,
                line,
                script_object,
                alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                    var_name.to_string(),
                )))),
            );
            member.is_getter = true;
            stack.push(alloc_current(Box::new(member)));
            return;
        }
        if let Some(var_name) = method_text.strip_prefix("__set__")
            && args.len() == 1
        {
            let Some(value) = args.into_iter().next() else {
                return;
            };
            let member_name_item = Box::new(DirectValueActionItem::new_value(PushValue::Str(
                var_name.to_string(),
            )));
            handle_set_member(
                stack,
                &HandleSetMemberInputs {
                    setter: true,
                    value,
                    member_name: alloc_current(member_name_item),
                    object: script_object,
                    src: &src,
                    line: &line,
                },
                &mut HandleSetMemberOutputs { local_data, output },
            );
            return;
        }
    }
    stack.push(alloc_current(Box::new(CallMethodActionItem::new(
        src,
        line,
        script_object,
        method_name,
        args,
    ))));
}

/// Java `ActionNewObject.translate`.
pub fn new_object(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let object_name = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_argument_items(stack, num_args);
    stack.push(alloc_current(Box::new(NewObjectActionItem::new(
        src_of(action),
        line_of(local_data),
        object_name,
        args,
    ))));
}

/// Java `ActionNewMethod.translate`.
pub fn new_method(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let method_name = pop_required(stack);
    let script_object = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_argument_items(stack, num_args);
    stack.push(alloc_current(Box::new(NewMethodActionItem::new(
        src_of(action),
        line_of(local_data),
        script_object,
        method_name,
        args,
    ))));
}

/// Java `ActionInitArray.translate`.
pub fn init_array(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let num_args = pop_long(stack);
    let args = pop_init_argument_items(stack, num_args, "ActionInitArray");
    stack.push(alloc_current(Box::new(InitArrayActionItem::new(
        src_of(action),
        line_of(local_data),
        args,
    ))));
}

/// Java `ActionInitObject.translate`.
pub fn init_object(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let num_args = pop_long(stack);
    let mut values = Vec::new();
    let mut names = Vec::new();
    let mut remaining = num_args;
    while remaining > 0 {
        values.push(pop_initializer_argument(
            stack,
            num_args,
            "ActionInitObject",
        ));
        names.push(pop_initializer_argument(
            stack,
            num_args,
            "ActionInitObject",
        ));
        remaining -= 1;
    }
    stack.push(alloc_current(Box::new(InitObjectActionItem::new(
        src_of(action),
        line_of(local_data),
        names,
        values,
    ))));
}

/// Java `ActionImplementsOp.translate` (SWF7).
pub fn implements_op(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let subclass = pop_required(stack);
    let count = pop_long(stack);
    let superclasses = pop_argument_items(stack, count);
    stack.add_to_output(alloc_current(Box::new(ImplementsOpActionItem::new(
        src_of(action),
        line_of(local_data),
        subclass,
        superclasses,
    ))));
}

/// Java flashlite `ActionFSCommand2.translate` (note:
/// the result is pushed, upstream-style).
pub fn fscommand2(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let num_args = pop_long(stack);
    let args = pop_argument_items(stack, num_args);
    stack.push(alloc_current(Box::new(FSCommand2ActionItem::new(
        src_of(action),
        line_of(local_data),
        args,
    ))));
}
