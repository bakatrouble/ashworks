// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSetMember` inner body split from `vars`
//! for the layout limit.

use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, GetMemberActionItem, IncrementActionItem, PostDecrementActionItem,
    PostIncrementActionItem, SetMemberActionItem, SetTypeActionItem, StoreRegisterActionItem,
    TemporaryRegister, TemporaryRegisterMark,
};
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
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

/// Arguments for [`handle_set_member_inner`].
pub(super) struct HandleSetMemberInnerArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub setter: bool,
    pub value: ItemId,
    pub member_name: ItemId,
    pub object: ItemId,
    pub src: Option<&'a1 SourceId>,
    pub line: Option<&'a2 SourceId>,
    pub local_data: &'a3 mut dyn BaseLocalData,
    pub stack: &'a4 mut TranslateStack,
    pub output: &'a5 mut Vec<ItemId>,
}

/// Shared state of the set-member helpers.
struct SetMemberWalk<'a> {
    setter: bool,
    value: ItemId,
    member_name: ItemId,
    object: ItemId,
    src: Option<SourceId>,
    line: Option<SourceId>,
    local_data: &'a mut dyn BaseLocalData,
    stack: &'a mut TranslateStack,
    output: &'a mut Vec<ItemId>,
    value_rc: ItemRc,
    object_rc: ItemRc,
    member_name_rc: ItemRc,
}

pub(super) fn handle_set_member_inner(args: HandleSetMemberInnerArgs<'_, '_, '_, '_, '_>) {
    let HandleSetMemberInnerArgs {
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
    let mut walk = SetMemberWalk {
        setter,
        value,
        member_name,
        object,
        src: src.copied(),
        line: line.copied(),
        local_data,
        stack,
        output,
        value_rc: must_rc(value),
        object_rc: must_rc(object),
        member_name_rc: must_rc(member_name),
    };
    if try_member_increment(&mut walk) {
        return;
    }
    let mut set_mem = SetMemberActionItem::new(
        walk.src,
        walk.line,
        walk.object,
        walk.member_name,
        walk.value,
    );
    set_mem.is_setter = walk.setter;
    apply_compound_member(&mut walk, &mut set_mem);
    // StoreRegister define handling.
    let Some(set_mem) = finish_store_register(&mut walk, set_mem) else {
        return;
    };
    walk.stack.add_to_output(alloc_current(Box::new(set_mem)));
}

/// Member-object increment branches; `true` handled.
fn try_member_increment(walk: &mut SetMemberWalk<'_>) -> bool {
    // Member-walk.object increment branches.
    for increment in [true, false] {
        let member = if increment {
            walk.value_rc
                .as_any()
                .downcast_ref::<IncrementActionItem>()
                .and_then(|item| {
                    let rc = must_rc(item.object);
                    rc.as_any()
                        .downcast_ref::<GetMemberActionItem>()
                        .map(GetMemberActionItem::arena_copy)
                })
                .map(|gm| (gm.object, gm.member_name, gm.arena_copy()))
        } else {
            walk.value_rc
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .and_then(|item| {
                    let rc = must_rc(item.object);
                    rc.as_any()
                        .downcast_ref::<GetMemberActionItem>()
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
                    item.value_equals(&must_rc(must_with_item(walk.object, |item| {
                        item.get_through_duplicate(walk.object)
                    })))
                },
            )
            .unwrap_or_default()
            && with_item(get_member.member_name, |item| {
                item.item_equals(&walk.member_name_rc)
            })
            .unwrap_or_default()
        {
            let mut rebuilt = GetMemberActionItem::new(
                walk.src,
                walk.line,
                must_with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                }),
                member_name_clone,
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(rebuilt.object, walk.object, walk.output, walk.stack);
            let rebuilt_id = alloc_current(Box::new(rebuilt));
            let through = must_with_item(rebuilt_id, |item| item.get_through_duplicate(rebuilt_id));
            if increment {
                if walk.setter {
                    walk.stack
                        .add_to_output(alloc_current(Box::new(PreIncrementActionItem::new(
                            walk.src, walk.line, through,
                        ))));
                } else {
                    walk.stack.add_to_output(alloc_current(Box::new(
                        PostIncrementActionItem::new(walk.src, walk.line, through),
                    )));
                }
            } else if walk.setter {
                walk.stack
                    .add_to_output(alloc_current(Box::new(PreDecrementActionItem::new(
                        walk.src, walk.line, through,
                    ))));
            } else {
                walk.stack
                    .add_to_output(alloc_current(Box::new(PostDecrementActionItem::new(
                        walk.src, walk.line, through,
                    ))));
            }
            return true;
        }
    }
    false
}

/// Compound detection on the set-member item.
fn apply_compound_member(walk: &mut SetMemberWalk<'_>, set_mem: &mut SetMemberActionItem) {
    // Compound detection.
    let mut inside = must_with_item(walk.value, |item| item.get_not_coerced_no_dup(walk.value));
    if let Some(register) = must_rc(inside)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
    {
        inside = GraphTargetItem::base(register).value_required();
    }
    if is_compoundable_binary_op(inside)
        && !walk.object_rc.has_side_effect()
        && !walk.member_name_rc.has_side_effect()
        && let Some((left, right, operator)) = binary_op_sides(inside)
        && let Some(get_member) = with_item(left, |item| {
            item.as_any()
                .downcast_ref::<GetMemberActionItem>()
                .map(GetMemberActionItem::arena_copy)
        })
        .flatten()
        && objects_value_equals(
            must_with_item(walk.object, |item| item.get_through_duplicate(walk.object)),
            with_item(get_member.object, |item| {
                item.get_through_duplicate(get_member.object)
            })
            .unwrap_or(get_member.object),
        )
        && objects_value_equals(walk.member_name, get_member.member_name)
    {
        cleanup_temp(walk.object, get_member.object, walk.output, walk.stack);
        set_mem.set_compound_value(Some(right));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object =
            must_with_item(walk.object, |item| item.get_through_duplicate(walk.object));
    }
}

/// StoreRegister define handling; `None` when handled.
fn finish_store_register(
    walk: &mut SetMemberWalk<'_>,
    mut set_mem: SetMemberActionItem,
) -> Option<SetMemberActionItem> {
    // StoreRegister define handling.
    if let Some(register) = walk
        .value_rc
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value();
        let inner_value_id = GraphTargetItem::base(register).value_required();
        set_mem.set_value(inner_value_id);
        let object_item = set_mem.get_object();
        let mut replacement: Option<ItemId> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(member) = must_rc(increment.object)
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&must_rc(object_item))
        {
            replacement = Some(alloc_current(Box::new(PreIncrementActionItem::new(
                walk.src,
                walk.line,
                increment.object,
            ))));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(member) = must_rc(decrement.object)
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&must_rc(object_item))
        {
            replacement = Some(alloc_current(Box::new(PreDecrementActionItem::new(
                walk.src,
                walk.line,
                decrement.object,
            ))));
        } else {
            let owned_register = alloc_current(clone_id(walk.value));
            with_item_mut(owned_register, |item| {
                if let Some(item) = item.as_any_mut().downcast_mut::<StoreRegisterActionItem>() {
                    item.temporary = true;
                }
            });
            set_mem.set_value(owned_register);
        }
        let ret_item = replacement.unwrap_or_else(|| alloc_current(Box::new(set_mem)));
        let temporary = TemporaryRegister::new(register_number, ret_item);
        variables_put(
            walk.local_data,
            format!("__register{register_number}"),
            alloc_current(Box::new(temporary.arena_copy())),
        );
        walk.stack
            .add_to_output(alloc_current(Box::new(TemporaryRegisterMark::new(
                temporary,
            ))));
        return None;
    }
    Some(set_mem)
}
