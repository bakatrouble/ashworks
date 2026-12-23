// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSetMember` inner body split from `vars`
//! for the layout limit.

use crate::graph::graph_target_item::GraphTargetItem;

use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, GetMemberActionItem, IncrementActionItem, PostDecrementActionItem,
    PostIncrementActionItem, SetMemberActionItem, SetTypeActionItem, StoreRegisterActionItem,
    TemporaryRegister, TemporaryRegisterMark,
};
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::vars::{cleanup_temp, variables_put};
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::with_item_mut;
use crate::graph::model::compoundable_binary_op::binary_op_sides;
use crate::graph::model::compoundable_binary_op::is_compoundable_binary_op;
use crate::graph::unit_arena::must_rc;

/// Read-only inputs of [`handle_set_member_inner`].
pub(super) struct HandleSetMemberInnerInputs<'a> {
    pub setter: bool,
    pub value: ItemId,
    pub member_name: ItemId,
    pub object: ItemId,
    pub src: Option<&'a SourceId>,
    pub line: Option<&'a SourceId>,
}

/// Mutable outputs of [`handle_set_member_inner`].
pub(super) struct HandleSetMemberInnerOutputs<'a> {
    pub local_data: &'a mut dyn BaseLocalData,
    pub output: &'a mut Vec<ItemId>,
}

/// Shared state of the set-member helpers.
/// Read-only inputs of [`try_member_increment`].
struct SetMemberWalkInputs {
    setter: bool,
    value: ItemId,
    member_name: ItemId,
    object: ItemId,
    src: Option<SourceId>,
    line: Option<SourceId>,
    value_rc: ItemRc,
    object_rc: ItemRc,
}

/// Mutable outputs of [`try_member_increment`].
struct SetMemberWalkOutputs<'a> {
    local_data: &'a mut dyn BaseLocalData,
    output: &'a mut Vec<ItemId>,
}

pub(super) fn handle_set_member_compound(
    stack: &mut TranslateStack,
    inputs: &HandleSetMemberInnerInputs<'_>,
    outputs: &mut HandleSetMemberInnerOutputs<'_>,
) {
    let setter = inputs.setter;
    let value = inputs.value;
    let member_name = inputs.member_name;
    let object = inputs.object;
    let src = inputs.src;
    let line = inputs.line;
    let local_data = &mut *outputs.local_data;
    let output = &mut *outputs.output;

    let walk_inputs = SetMemberWalkInputs {
        setter,
        value,
        member_name,
        object,
        src: src.copied(),
        line: line.copied(),
        value_rc: must_rc(value),
        object_rc: must_rc(object),
    };
    let member_name_rc = must_rc(member_name);
    let mut walk_outputs = SetMemberWalkOutputs { local_data, output };
    if try_member_increment(stack, &member_name_rc, &walk_inputs, &mut walk_outputs) {
        return;
    }
    let mut set_mem = SetMemberActionItem::new(
        walk_inputs.src,
        walk_inputs.line,
        walk_inputs.object,
        walk_inputs.member_name,
        walk_inputs.value,
    );
    set_mem.is_setter = walk_inputs.setter;
    apply_compound_member(
        stack,
        &member_name_rc,
        &walk_inputs,
        &mut walk_outputs,
        &mut set_mem,
    );
    // StoreRegister define handling.
    let Some(set_mem) = finish_store_register(stack, &walk_inputs, &mut walk_outputs, set_mem)
    else {
        return;
    };
    stack.add_to_output(alloc_current(Box::new(set_mem)));
}

/// Member-object increment branches; `true` handled.
fn try_member_increment(
    stack: &mut TranslateStack,
    member_name_rc: &ItemRc,
    inputs: &SetMemberWalkInputs,
    outputs: &mut SetMemberWalkOutputs<'_>,
) -> bool {
    // Member-inputs.object increment branches.
    for increment in [true, false] {
        let member = if increment {
            inputs
                .value_rc
                .as_item::<IncrementActionItem>()
                .and_then(|item| {
                    let rc = must_rc(item.object);
                    rc.as_item::<GetMemberActionItem>()
                        .map(GetMemberActionItem::arena_copy)
                })
                .map(|gm| (gm.object, gm.member_name, gm.arena_copy()))
        } else {
            inputs
                .value_rc
                .as_item::<DecrementActionItem>()
                .and_then(|item| {
                    let rc = must_rc(item.object);
                    rc.as_item::<GetMemberActionItem>()
                        .map(GetMemberActionItem::arena_copy)
                })
                .map(|gm| (gm.object, gm.member_name, gm.arena_copy()))
        };
        if let Some((member_object, member_name_clone, get_member)) = member
            && with_item(
                must_with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                }),
                |item| {
                    item.value_equals(&must_rc(must_with_item(inputs.object, |item| {
                        item.get_through_duplicate(inputs.object)
                    })))
                },
            )
            .unwrap_or_default()
            && with_item(get_member.member_name, |item| {
                item.item_equals(member_name_rc)
            })
            .unwrap_or_default()
        {
            let mut rebuilt = GetMemberActionItem::new(
                inputs.src,
                inputs.line,
                must_with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                }),
                member_name_clone,
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(rebuilt.object, inputs.object, outputs.output, stack);
            let rebuilt_id = alloc_current(Box::new(rebuilt));
            let through = must_with_item(rebuilt_id, |item| item.get_through_duplicate(rebuilt_id));
            if increment {
                if inputs.setter {
                    stack.add_to_output(alloc_current(Box::new(PreIncrementActionItem::new(
                        inputs.src,
                        inputs.line,
                        through,
                    ))));
                } else {
                    stack.add_to_output(alloc_current(Box::new(PostIncrementActionItem::new(
                        inputs.src,
                        inputs.line,
                        through,
                    ))));
                }
            } else if inputs.setter {
                stack.add_to_output(alloc_current(Box::new(PreDecrementActionItem::new(
                    inputs.src,
                    inputs.line,
                    through,
                ))));
            } else {
                stack.add_to_output(alloc_current(Box::new(PostDecrementActionItem::new(
                    inputs.src,
                    inputs.line,
                    through,
                ))));
            }
            return true;
        }
    }
    false
}

/// Compound detection on the set-member item.
fn apply_compound_member(
    stack: &mut TranslateStack,
    member_name_rc: &ItemRc,
    inputs: &SetMemberWalkInputs,
    outputs: &mut SetMemberWalkOutputs<'_>,
    set_mem: &mut SetMemberActionItem,
) {
    // Compound detection.
    let mut inside = must_with_item(inputs.value, |item| {
        item.get_not_coerced_no_dup(inputs.value)
    });
    if let Some(register) = must_rc(inside).as_item::<StoreRegisterActionItem>() {
        inside = register.base().value_required();
    }
    if is_compoundable_binary_op(inside)
        && !inputs.object_rc.has_side_effect()
        && !member_name_rc.has_side_effect()
        && let Some((left, right, operator)) = binary_op_sides(inside)
        && let Some(get_member) = with_item(left, |item| {
            item.as_item::<GetMemberActionItem>()
                .map(GetMemberActionItem::arena_copy)
        })
        .flatten()
        && objects_value_equals(
            must_with_item(inputs.object, |item| {
                item.get_through_duplicate(inputs.object)
            }),
            with_item(get_member.object, |item| {
                item.get_through_duplicate(get_member.object)
            })
            .unwrap_or(get_member.object),
        )
        && objects_value_equals(inputs.member_name, get_member.member_name)
    {
        cleanup_temp(inputs.object, get_member.object, outputs.output, stack);
        set_mem.set_compound_value(Some(right));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object = must_with_item(inputs.object, |item| {
            item.get_through_duplicate(inputs.object)
        });
    }
}

/// StoreRegister define handling; `None` when handled.
fn finish_store_register(
    stack: &mut TranslateStack,
    inputs: &SetMemberWalkInputs,
    outputs: &mut SetMemberWalkOutputs<'_>,
    mut set_mem: SetMemberActionItem,
) -> Option<SetMemberActionItem> {
    // StoreRegister define handling.
    if let Some(register) = inputs.value_rc.as_item::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value();
        let inner_value_id = register.base().value_required();
        set_mem.set_value(inner_value_id);
        let object_item = set_mem.get_object();
        let mut replacement: Option<ItemId> = None;
        if let Some(increment) = inner_value.as_item::<IncrementActionItem>()
            && let Some(member) = must_rc(increment.object).as_item::<GetMemberActionItem>()
            && member.value_equals(&must_rc(object_item))
        {
            replacement = Some(alloc_current(Box::new(PreIncrementActionItem::new(
                inputs.src,
                inputs.line,
                increment.object,
            ))));
        } else if let Some(decrement) = inner_value.as_item::<DecrementActionItem>()
            && let Some(member) = must_rc(decrement.object).as_item::<GetMemberActionItem>()
            && member.value_equals(&must_rc(object_item))
        {
            replacement = Some(alloc_current(Box::new(PreDecrementActionItem::new(
                inputs.src,
                inputs.line,
                decrement.object,
            ))));
        } else {
            let owned_register = alloc_current(clone_id(inputs.value));
            with_item_mut(owned_register, |item| {
                if let Some(item) = item.downcast_mut::<StoreRegisterActionItem>() {
                    item.temporary = true;
                }
            });
            set_mem.set_value(owned_register);
        }
        let ret_item = replacement.unwrap_or_else(|| alloc_current(Box::new(set_mem)));
        let temporary = TemporaryRegister::new(register_number, ret_item);
        variables_put(
            outputs.local_data,
            format!("__register{register_number}"),
            alloc_current(Box::new(temporary.arena_copy())),
        );
        stack.add_to_output(alloc_current(Box::new(TemporaryRegisterMark::new(
            temporary,
        ))));
        return None;
    }
    Some(set_mem)
}
