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
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

use super::vars::handle_set_member;
use super::{line_of, pop_initializer_argument, pop_long, src_of};

fn pop_args(stack: &mut TranslateStack, count: i64) -> Vec<Box<dyn GraphTargetItem>> {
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
) -> Vec<Box<dyn GraphTargetItem>> {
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
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    let function_name = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_args(stack, num_args);
    let mut item = CallFunctionActionItem::new(src, line, function_name.clone_box(), args);
    let key = crate::flash::action::model::action_item::to_string_no_quotes_text(
        function_name.as_ref(),
        &LocalData::empty(),
    );
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        item.calculated_function = ld
            .functions
            .borrow()
            .get(&key)
            .map(|function| function.clone_box());
    }
    stack.push(Box::new(item));
}

/// Java `ActionCallMethod.translate` (with the
/// `__get__`/`__set__` accessor forms).
#[allow(
    clippy::too_many_lines,
    reason = "Java translate body ported as written"
)]
pub fn call_method(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    let method_name = pop_required(stack);
    let script_object = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_args(stack, num_args);
    if let Some(direct) = method_name.as_any().downcast_ref::<DirectValueActionItem>()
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
                Box::new(DirectValueActionItem::new_value(
                    crate::flash::action::swf4::push::PushValue::Str(var_name.to_string()),
                )),
            );
            member.is_getter = true;
            stack.push(Box::new(member));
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
                value.as_ref(),
                member_name_item.as_ref(),
                script_object.as_ref(),
                &src,
                &line,
                local_data,
                stack,
                output,
            );
            return;
        }
    }
    stack.push(Box::new(CallMethodActionItem::new(
        src,
        line,
        script_object,
        method_name,
        args,
    )));
}

/// Java `ActionNewObject.translate`.
pub fn new_object(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let object_name = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_args(stack, num_args);
    stack.push(Box::new(NewObjectActionItem::new(
        src_of(action),
        line_of(local_data),
        object_name,
        args,
    )));
}

/// Java `ActionNewMethod.translate`.
pub fn new_method(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let method_name = pop_required(stack);
    let script_object = pop_required(stack);
    let num_args = pop_long(stack);
    let args = pop_args(stack, num_args);
    stack.push(Box::new(NewMethodActionItem::new(
        src_of(action),
        line_of(local_data),
        script_object,
        method_name,
        args,
    )));
}

/// Java `ActionInitArray.translate`.
pub fn init_array(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let num_args = pop_long(stack);
    let args = pop_init_args(stack, num_args, "ActionInitArray");
    stack.push(Box::new(InitArrayActionItem::new(
        src_of(action),
        line_of(local_data),
        args,
    )));
}

/// Java `ActionInitObject.translate`.
pub fn init_object(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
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
    stack.push(Box::new(InitObjectActionItem::new(
        src_of(action),
        line_of(local_data),
        names,
        values,
    )));
}

/// Java `ActionImplementsOp.translate` (SWF7).
pub fn implements_op(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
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
    _output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let num_args = pop_long(stack);
    let args = pop_args(stack, num_args);
    stack.push(Box::new(FSCommand2ActionItem::new(
        src_of(action),
        line_of(local_data),
        args,
    )));
}
