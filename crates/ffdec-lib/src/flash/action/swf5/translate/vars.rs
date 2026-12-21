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

use super::vars_inner::handle_set_member_inner;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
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
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.allow_swap(output);
    let value = pop_required(stack);
    let name = pop_required(stack);
    if let Some(text) = name_string(&**crate::graph::unit_arena::must_rc(name)) {
        variables_put(local_data, text, crate::graph::item_arena::clone_id(value));
    }
    stack.add_to_output(Box::new(DefineLocalActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(name)),
        Some(crate::graph::item_arena::alloc_current(
            crate::graph::item_arena::clone_id(value),
        )),
    )));
}

/// Java `ActionDefineLocal2.translate`.
pub fn define_local2(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let name = pop_required(stack);
    stack.add_to_output(Box::new(DefineLocalActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(name)),
        None,
    )));
}

/// Java `ActionSetMember.cleanupTemp`.
pub(super) fn cleanup_temp(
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
    src: &Option<crate::graph::item_arena::SourceId>,
    line: &Option<crate::graph::item_arena::SourceId>,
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
                .map(|item| crate::graph::item_arena::clone_id(item.object))
        } else {
            value
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .map(|item| crate::graph::item_arena::clone_id(item.object))
        };
        if let Some(operand) = operand
            && stack
                .peek_ref_rc()
                .is_some_and(|top| top.value_equals(&std::rc::Rc::new(operand.clone_box())))
        {
            stack.pop();
            if increment {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    PostIncrementActionItem::new(
                        *src,
                        *line,
                        crate::graph::item_arena::alloc_current(operand),
                    ),
                )));
            } else {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    PostDecrementActionItem::new(
                        *src,
                        *line,
                        crate::graph::item_arena::alloc_current(operand),
                    ),
                )));
            }
            if setter {
                stack.push(crate::graph::item_arena::alloc_current(Box::new(
                    AnyItem::new(),
                )));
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
            stack.push(last);
            stack.move_to_stack(output);
        }
    }
}

/// Java `ActionSetMember.translate`.
pub fn set_member(
    src: &Option<crate::graph::item_arena::SourceId>,
    line: &Option<crate::graph::item_arena::SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    stack.finish_block(output);
    stack.allow_swap(output);
    stack.move_to_stack(output);
    let value_box = pop_required(stack);
    let value_id =
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value_box));
    let value =
        crate::graph::item_arena::with_item(value_id, |item| item.get_through_duplicate(value_id))
            .unwrap_or(value_id);
    let member_name = pop_required(stack);
    let object = pop_required(stack);
    handle_set_member(
        false,
        &**crate::graph::unit_arena::must_rc(value),
        &**crate::graph::unit_arena::must_rc(member_name),
        &**crate::graph::unit_arena::must_rc(object),
        src,
        line,
        local_data,
        stack,
        output,
    );
}
