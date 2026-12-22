// SPDX-License-Identifier: LGPL-3.0-or-later
//! Variable/member/register SWF5 translations:
//! DefineLocal(2), SetMember (incl. the shared
//! `handleSetMember`), StoreRegister, PushDuplicate
//! and StackSwap.
//!
//! Documented deviations: see the `translate` module
//! doc (identity branches skipped).

use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::{
    DecrementActionItem, DefineLocalActionItem, IncrementActionItem, PostDecrementActionItem,
    PostIncrementActionItem,
};
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::action::swf5::translate::vars_inner::HandleSetMemberInnerArgs;

use super::vars_inner::handle_set_member_inner;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::with_item;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::translate_stack::TranslateStack;
use crate::graph::unit_arena::must_rc;

fn name_string(item: ItemId) -> Option<String> {
    with_item(item, |item| {
        if let Some(direct) = item.as_any().downcast_ref::<DirectValueActionItem>() {
            return Some(direct.to_string_no_quotes(&LocalData::empty()));
        }
        if item.is_compile_time() {
            return item.get_result().map(|result| result.to_string_value());
        }
        None
    })
    .flatten()
}

pub(crate) fn variables_put(local_data: &mut dyn BaseLocalData, name: String, value: ItemId) {
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        ld.variables.borrow_mut().insert(name, value);
    }
}

/// Java `ActionDefineLocal.translate`.
pub fn define_local(
    src: Option<SourceId>,
    line: Option<SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.allow_swap(output);
    let value = pop_required(stack);
    let name = pop_required(stack);
    if let Some(text) = name_string(name) {
        variables_put(local_data, text, value);
    }
    stack.add_to_output(alloc_current(Box::new(DefineLocalActionItem::new(
        src,
        line,
        name,
        Some(value),
    ))));
}

/// Java `ActionDefineLocal2.translate`.
pub fn define_local2(
    src: Option<SourceId>,
    line: Option<SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let name = pop_required(stack);
    stack.add_to_output(alloc_current(Box::new(DefineLocalActionItem::new(
        src, line, name, None,
    ))));
}

/// Java `ActionSetMember.cleanupTemp`.
pub(super) fn cleanup_temp(
    dup1: ItemId,
    dup2: ItemId,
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
        current_arena().and_then(|arena| {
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

/// Arguments for [`handle_set_member`].
pub struct HandleSetMemberArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub setter: bool,
    pub value: ItemId,
    pub member_name: ItemId,
    pub object: ItemId,
    pub src: &'a1 Option<SourceId>,
    pub line: &'a2 Option<SourceId>,
    pub local_data: &'a3 mut dyn BaseLocalData,
    pub stack: &'a4 mut TranslateStack,
    pub output: &'a5 mut Vec<ItemId>,
}

/// Java `ActionSetMember.handleSetMember` (setter =
/// the `__set__` CallMethod form).
pub fn handle_set_member(args: HandleSetMemberArgs<'_, '_, '_, '_, '_>) {
    let HandleSetMemberArgs {
        setter,
        value,
        member_name,
        object,
        src,
        line,
        local_data,
        stack,
        output,
    } = args;
    let value_rc = must_rc(value);
    // Pre-try increment/decrement stack-top branches.
    for increment in [true, false] {
        let operand = if increment {
            value_rc
                .as_any()
                .downcast_ref::<IncrementActionItem>()
                .map(|item| item.object)
        } else {
            value_rc
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .map(|item| item.object)
        };
        if let Some(operand) = operand
            && stack
                .peek_ref_rc()
                .is_some_and(|top| top.value_equals(&must_rc(operand)))
        {
            stack.pop();
            if increment {
                stack.push(alloc_current(Box::new(PostIncrementActionItem::new(
                    *src, *line, operand,
                ))));
            } else {
                stack.push(alloc_current(Box::new(PostDecrementActionItem::new(
                    *src, *line, operand,
                ))));
            }
            if setter {
                stack.push(alloc_current(Box::new(AnyItem::new())));
            }
            return;
        }
    }
    // Try body (the setter finally below runs on every
    // exit path through it, as in Java).
    handle_set_member_inner(HandleSetMemberInnerArgs {
        setter,
        value,
        member_name,
        object,
        src: src.as_ref(),
        line: line.as_ref(),
        local_data,
        stack,
        output,
    });
    if setter {
        stack.finish_block(output);
        if let Some(last) = output.pop() {
            stack.push(last);
            stack.move_to_stack(output);
        }
    }
}

/// Java `ActionSetMember.translate`.
pub fn set_member(
    src: &Option<SourceId>,
    line: &Option<SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.finish_block(output);
    stack.allow_swap(output);
    stack.move_to_stack(output);
    let value_box = pop_required(stack);
    let value_id = value_box;
    let value =
        with_item(value_id, |item| item.get_through_duplicate(value_id)).unwrap_or(value_id);
    let member_name = pop_required(stack);
    let object = pop_required(stack);
    handle_set_member(HandleSetMemberArgs {
        setter: false,
        value,
        member_name,
        object,
        src,
        line,
        local_data,
        stack,
        output,
    });
}
