// SPDX-License-Identifier: LGPL-3.0-or-later
//! Variable/member/register SWF5 translations:
//! DefineLocal(2), SetMember (incl. the shared
//! `handleSetMember`), StoreRegister, PushDuplicate
//! and StackSwap.
//!
//! Documented deviations: see the `translate` module
//! doc (identity branches skipped).

use std::rc::Rc;

use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, DefineLocalActionItem, GetMemberActionItem, IncrementActionItem,
    PostDecrementActionItem, PostIncrementActionItem, SetMemberActionItem, SetTypeActionItem,
    StoreRegisterActionItem, TemporaryRegister, TemporaryRegisterMark,
};
use crate::flash::action::swf4::translate::pop_required;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::item_arena::ItemId;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::translate_stack::TranslateStack;

fn name_string(item: &dyn GraphTargetItem) -> Option<String> {
    if let Some(direct) = item.as_any().downcast_ref::<DirectValueActionItem>() {
        return Some(direct.to_string_no_quotes(&LocalData::empty()));
    }
    if item.is_compile_time() {
        return item.get_result().map(|result| result.to_string_value());
    }
    None
}

pub(crate) fn variables_put(
    local_data: &mut dyn BaseLocalData,
    name: String,
    value: Box<dyn GraphTargetItem>,
) {
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        ld.variables.borrow_mut().insert(name, value);
    }
}

/// Java `ActionDefineLocal.translate`.
pub fn define_local(
    src: Option<Rc<dyn GraphSourceItem>>,
    line: Option<Rc<dyn GraphSourceItem>>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.allow_swap(output);
    let value = pop_required(stack);
    let name = pop_required(stack);
    if let Some(text) = name_string(name.as_ref()) {
        variables_put(local_data, text, value.clone_box());
    }
    stack.add_to_output(Box::new(DefineLocalActionItem::new(
        src,
        line,
        name,
        Some(value),
    )));
}

/// Java `ActionDefineLocal2.translate`.
pub fn define_local2(
    src: Option<Rc<dyn GraphSourceItem>>,
    line: Option<Rc<dyn GraphSourceItem>>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let name = pop_required(stack);
    stack.add_to_output(Box::new(DefineLocalActionItem::new(src, line, name, None)));
}

/// Java `ActionSetMember.cleanupTemp`.
fn cleanup_temp(
    dup1: &dyn GraphTargetItem,
    dup2: &dyn GraphTargetItem,
    output: &mut Vec<ItemId>,
    stack: &mut TranslateStack,
) {
    let index1 = temp_index_of(dup1).unwrap_or(-1);
    let index2 = temp_index_of(dup2).unwrap_or(-1);
    if index1 > -1 && index2 > -1 && index1 != index2 {
        return;
    }
    let index = if index1 < 0 { index2 } else { index1 };
    stack.finish_block(output);
    let sti_temp = output.last().and_then(|id| {
        crate::graph::item_arena::current_arena().and_then(|arena| {
            arena
                .borrow()
                .get(*id)
                .as_any()
                .downcast_ref::<SetTemporaryItem>()
                .map(|st| st.temp_index)
        })
    });
    if sti_temp == Some(index) {
        output.pop();
    }
}

/// Java `ActionSetMember.handleSetMember` (setter =
/// the `__set__` CallMethod form).
#[expect(clippy::too_many_arguments, reason = "mirrors the Java statics")]
pub fn handle_set_member(
    setter: bool,
    value: &dyn GraphTargetItem,
    member_name: &dyn GraphTargetItem,
    object: &dyn GraphTargetItem,
    src: &Option<Rc<dyn GraphSourceItem>>,
    line: &Option<Rc<dyn GraphSourceItem>>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    // Pre-try increment/decrement stack-top branches.
    for increment in [true, false] {
        let operand = if increment {
            value
                .as_any()
                .downcast_ref::<IncrementActionItem>()
                .map(|item| item.object.clone_box())
        } else {
            value
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .map(|item| item.object.clone_box())
        };
        if let Some(operand) = operand
            && stack
                .peek_ref_rc()
                .is_some_and(|top| top.value_equals(operand.as_ref()))
        {
            stack.pop();
            if increment {
                stack.push(Box::new(PostIncrementActionItem::new(
                    src.clone(),
                    line.clone(),
                    operand,
                )));
            } else {
                stack.push(Box::new(PostDecrementActionItem::new(
                    src.clone(),
                    line.clone(),
                    operand,
                )));
            }
            if setter {
                stack.push(Box::new(AnyItem::new()));
            }
            return;
        }
    }
    // Try body (the setter finally below runs on every
    // exit path through it, as in Java).
    handle_set_member_inner(
        setter,
        value,
        member_name,
        object,
        src.as_ref(),
        line.as_ref(),
        local_data,
        stack,
        output,
    );
    if setter {
        stack.finish_block(output);
        if let Some(last) = output.pop() {
            stack.push_id(last);
            stack.move_to_stack(output);
        }
    }
}

#[expect(clippy::too_many_lines, reason = "Java try body ported as written")]
#[expect(clippy::too_many_arguments, reason = "mirrors the Java statics")]
fn handle_set_member_inner(
    setter: bool,
    value: &dyn GraphTargetItem,
    member_name: &dyn GraphTargetItem,
    object: &dyn GraphTargetItem,
    src: Option<&Rc<dyn GraphSourceItem>>,
    line: Option<&Rc<dyn GraphSourceItem>>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    // Member-object increment branches.
    for increment in [true, false] {
        let member = if increment {
            value
                .as_any()
                .downcast_ref::<IncrementActionItem>()
                .and_then(|item| item.object.as_any().downcast_ref::<GetMemberActionItem>())
                .map(|gm| {
                    (
                        gm.object.clone_box(),
                        gm.member_name.clone_box(),
                        gm.clone(),
                    )
                })
        } else {
            value
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .and_then(|item| item.object.as_any().downcast_ref::<GetMemberActionItem>())
                .map(|gm| {
                    (
                        gm.object.clone_box(),
                        gm.member_name.clone_box(),
                        gm.clone(),
                    )
                })
        };
        if let Some((member_object, member_name_clone, get_member)) = member
            && member_object
                .get_through_duplicate()
                .value_equals(object.get_through_duplicate().as_ref())
            && get_member.member_name.item_equals(member_name)
        {
            let mut rebuilt = GetMemberActionItem::new(
                src.cloned(),
                line.cloned(),
                member_object.get_through_duplicate(),
                member_name_clone,
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(rebuilt.object.as_ref(), object, output, stack);
            let through = rebuilt.get_through_duplicate();
            if increment {
                if setter {
                    stack.add_to_output(Box::new(PreIncrementActionItem::new(
                        src.cloned(),
                        line.cloned(),
                        through,
                    )));
                } else {
                    stack.add_to_output(Box::new(PostIncrementActionItem::new(
                        src.cloned(),
                        line.cloned(),
                        through,
                    )));
                }
            } else if setter {
                stack.add_to_output(Box::new(PreDecrementActionItem::new(
                    src.cloned(),
                    line.cloned(),
                    through,
                )));
            } else {
                stack.add_to_output(Box::new(PostDecrementActionItem::new(
                    src.cloned(),
                    line.cloned(),
                    through,
                )));
            }
            return;
        }
    }
    let mut set_mem = SetMemberActionItem::new(
        src.cloned(),
        line.cloned(),
        object.clone_box(),
        member_name.clone_box(),
        value.clone_box(),
    );
    set_mem.is_setter = setter;
    // Compound detection.
    let mut inside = value.get_not_coerced_no_dup();
    if let Some(register) = inside.as_any().downcast_ref::<StoreRegisterActionItem>() {
        inside = register.value().clone_box();
    }
    if crate::graph::model::compoundable_binary_op::is_compoundable_binary_op(inside.as_ref())
        && !object.has_side_effect()
        && !member_name.has_side_effect()
        && let Some((left, right, operator)) =
            crate::graph::model::compoundable_binary_op::binary_op_sides(inside.as_ref())
        && let Some(get_member) = left.as_any().downcast_ref::<GetMemberActionItem>()
        && objects_value_equals(
            object.get_through_duplicate().as_ref(),
            get_member.object.get_through_duplicate().as_ref(),
        )
        && objects_value_equals(member_name, get_member.member_name.as_ref())
    {
        cleanup_temp(object, get_member.object.as_ref(), output, stack);
        set_mem.set_compound_value(Some(right));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object = object.get_through_duplicate();
    }
    // StoreRegister define handling.
    if let Some(register) = value.as_any().downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value().clone_box();
        set_mem.set_value(inner_value.clone_box());
        let object_item = set_mem.get_object();
        let mut replacement: Option<Box<dyn GraphTargetItem>> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(member) = increment
                .object
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(object_item.as_ref())
        {
            replacement = Some(Box::new(PreIncrementActionItem::new(
                src.cloned(),
                line.cloned(),
                increment.object.clone_box(),
            )));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(member) = decrement
                .object
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(object_item.as_ref())
        {
            replacement = Some(Box::new(PreDecrementActionItem::new(
                src.cloned(),
                line.cloned(),
                decrement.object.clone_box(),
            )));
        } else {
            let mut owned_register = value.clone_box();
            if let Some(item) = owned_register
                .as_any_mut()
                .downcast_mut::<StoreRegisterActionItem>()
            {
                item.temporary = true;
            }
            set_mem.set_value(owned_register);
        }
        let ret_item = replacement.unwrap_or_else(|| Box::new(set_mem));
        let temporary = TemporaryRegister::new(register_number, ret_item);
        variables_put(
            local_data,
            format!("__register{register_number}"),
            Box::new(temporary.clone()),
        );
        stack.add_to_output(Box::new(TemporaryRegisterMark::new(temporary)));
        return;
    }
    stack.add_to_output(Box::new(set_mem));
}

/// Java `ActionSetMember.translate`.
pub fn set_member(
    src: &Option<Rc<dyn GraphSourceItem>>,
    line: &Option<Rc<dyn GraphSourceItem>>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.finish_block(output);
    stack.allow_swap(output);
    stack.move_to_stack(output);
    let value = pop_required(stack).get_through_duplicate();
    let member_name = pop_required(stack);
    let object = pop_required(stack);
    handle_set_member(
        false,
        value.as_ref(),
        member_name.as_ref(),
        object.as_ref(),
        src,
        line,
        local_data,
        stack,
        output,
    );
}
