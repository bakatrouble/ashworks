// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dynamic-argument SWF5+ translations (call/new/
//! init-family, ImplementsOp, FSCommand2) plus
//! `popLong`-driven argument collection.

use crate::flash::action::action::Action;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::{
    CallFunctionActionItem, CallMethodActionItem, FSCommand2ActionItem, GetMemberActionItem,
    ImplementsOpActionItem, InitArrayActionItem, InitObjectActionItem, NewMethodActionItem,
    NewObjectActionItem,
};
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

use super::vars::handle_set_member;
use super::{line_of, pop_initializer_argument, pop_long, src_of};

fn pop_args(stack: &mut TranslateStack, count: i64) -> Vec<crate::graph::item_arena::ItemId> {
    let mut args = Vec::new();
    let mut remaining = count;
    while remaining > 0 {
        args.push(pop_required(stack));
        remaining -= 1;
    }
    args
}

fn pop_init_args(
    stack: &mut TranslateStack,
    count: i64,
    action_name: &str,
) -> Vec<crate::graph::item_arena::ItemId> {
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
    let args = pop_args(stack, num_args);
    let mut item = CallFunctionActionItem::new(src, line, function_name, args);
    let key = crate::flash::action::model::action_item::to_string_no_quotes_text(
        &**crate::graph::unit_arena::must_rc(function_name),
        &LocalData::empty(),
    );
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        item.calculated_function = ld
            .functions
            .borrow()
            .get(&key)
            .map(|function| function.clone_box())
            .map(crate::graph::item_arena::alloc_current);
    }
    stack.push(crate::graph::item_arena::alloc_current(Box::new(item)));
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
    let args = pop_args(stack, num_args);
    if let Some(direct) = crate::graph::unit_arena::must_rc(method_name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        && direct.is_string()
        && let Some(method_text) = direct.get_as_string()
    {
        if let Some(var_name) = method_text.strip_prefix("__get__")
            && args.is_empty()
        {
            let mut member = GetMemberActionItem::new(
                src,
                line,
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    script_object,
                )),
                crate::graph::item_arena::alloc_current(Box::new(
                    DirectValueActionItem::new_value(
                        crate::flash::action::swf4::push::PushValue::Str(var_name.to_string()),
                    ),
                )),
            );
            member.is_getter = true;
            stack.push(crate::graph::item_arena::alloc_current(Box::new(member)));
            return;
        }
        if let Some(var_name) = method_text.strip_prefix("__set__")
            && args.len() == 1
        {
            let Some(value) = args.into_iter().next() else {
                return;
            };
            let member_name_item = Box::new(DirectValueActionItem::new_value(
                crate::flash::action::swf4::push::PushValue::Str(var_name.to_string()),
            ));
            handle_set_member(
                true,
                &**crate::graph::unit_arena::must_rc(value),
                member_name_item.as_ref(),
                &**crate::graph::unit_arena::must_rc(script_object),
                &src,
                &line,
                local_data,
                stack,
                output,
            );
            return;
        }
    }
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        CallMethodActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                script_object,
            )),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                method_name,
            )),
            args,
        ),
    )));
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
    let args = pop_args(stack, num_args);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        NewObjectActionItem::new(
            src_of(action),
            line_of(local_data),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                object_name,
            )),
            args,
        ),
    )));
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
    let args = pop_args(stack, num_args);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        NewMethodActionItem::new(
            src_of(action),
            line_of(local_data),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                script_object,
            )),
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                method_name,
            )),
            args,
        ),
    )));
}

/// Java `ActionInitArray.translate`.
pub fn init_array(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let num_args = pop_long(stack);
    let args = pop_init_args(stack, num_args, "ActionInitArray");
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        InitArrayActionItem::new(src_of(action), line_of(local_data), args),
    )));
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
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        InitObjectActionItem::new(src_of(action), line_of(local_data), names, values),
    )));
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
    let superclasses = pop_args(stack, count);
    stack.add_to_output(Box::new(ImplementsOpActionItem::new(
        src_of(action),
        line_of(local_data),
        subclass,
        superclasses,
    )));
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
    let args = pop_args(stack, num_args);
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        FSCommand2ActionItem::new(src_of(action), line_of(local_data), args),
    )));
}
