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
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::with_item_mut;
use crate::graph::model::compoundable_binary_op::binary_op_sides;
use crate::graph::model::compoundable_binary_op::is_compoundable_binary_op;
use crate::graph::unit_arena::must_rc;

#[expect(clippy::too_many_lines, reason = "Java try body ported as written")]
#[expect(clippy::too_many_arguments, reason = "mirrors the Java statics")]
pub(super) fn handle_set_member_inner(
    setter: bool,
    value: ItemId,
    member_name: ItemId,
    object: ItemId,
    src: Option<&SourceId>,
    line: Option<&SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let value_rc = must_rc(value);
    let object_rc = must_rc(object);
    let member_name_rc = must_rc(member_name);
    // Member-object increment branches.
    for increment in [true, false] {
        let member = if increment {
            value_rc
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
            value_rc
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
                with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                })
                .unwrap_or_else(|| panic!("{}", "unit arena installed")),
                |item| {
                    item.value_equals(&must_rc(
                        with_item(object, |item| item.get_through_duplicate(object))
                            .unwrap_or_else(|| panic!("{}", "unit arena installed")),
                    ))
                },
            )
            .unwrap_or_default()
            && with_item(get_member.member_name, |item| {
                item.item_equals(&member_name_rc)
            })
            .unwrap_or_default()
        {
            let mut rebuilt = GetMemberActionItem::new(
                src.copied(),
                line.copied(),
                with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                })
                .unwrap_or_else(|| panic!("{}", "unit arena installed")),
                member_name_clone,
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(rebuilt.object, object, output, stack);
            let rebuilt_id = alloc_current(Box::new(rebuilt));
            let through = with_item(rebuilt_id, |item| item.get_through_duplicate(rebuilt_id))
                .unwrap_or_else(|| panic!("{}", "unit arena installed"));
            if increment {
                if setter {
                    stack.add_to_output(alloc_current(Box::new(PreIncrementActionItem::new(
                        src.copied(),
                        line.copied(),
                        through,
                    ))));
                } else {
                    stack.add_to_output(alloc_current(Box::new(PostIncrementActionItem::new(
                        src.copied(),
                        line.copied(),
                        through,
                    ))));
                }
            } else if setter {
                stack.add_to_output(alloc_current(Box::new(PreDecrementActionItem::new(
                    src.copied(),
                    line.copied(),
                    through,
                ))));
            } else {
                stack.add_to_output(alloc_current(Box::new(PostDecrementActionItem::new(
                    src.copied(),
                    line.copied(),
                    through,
                ))));
            }
            return;
        }
    }
    let mut set_mem =
        SetMemberActionItem::new(src.copied(), line.copied(), object, member_name, value);
    set_mem.is_setter = setter;
    // Compound detection.
    let mut inside = with_item(value, |item| item.get_not_coerced_no_dup(value))
        .unwrap_or_else(|| panic!("{}", "unit arena installed"));
    if let Some(register) = must_rc(inside)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
    {
        inside = GraphTargetItem::base(register)
            .value
            .unwrap_or_else(|| panic!("{}", "value set by constructor"));
    }
    if is_compoundable_binary_op(inside)
        && !object_rc.has_side_effect()
        && !member_name_rc.has_side_effect()
        && let Some((left, right, operator)) = binary_op_sides(inside)
        && let Some(get_member) = with_item(left, |item| {
            item.as_any()
                .downcast_ref::<GetMemberActionItem>()
                .map(GetMemberActionItem::arena_copy)
        })
        .flatten()
        && objects_value_equals(
            with_item(object, |item| item.get_through_duplicate(object))
                .unwrap_or_else(|| panic!("{}", "unit arena installed")),
            with_item(get_member.object, |item| {
                item.get_through_duplicate(get_member.object)
            })
            .unwrap_or(get_member.object),
        )
        && objects_value_equals(member_name, get_member.member_name)
    {
        cleanup_temp(object, get_member.object, output, stack);
        set_mem.set_compound_value(Some(right));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object = with_item(object, |item| item.get_through_duplicate(object))
            .unwrap_or_else(|| panic!("{}", "unit arena installed"));
    }
    // StoreRegister define handling.
    if let Some(register) = value_rc.as_any().downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value();
        let inner_value_id = GraphTargetItem::base(register)
            .value
            .unwrap_or_else(|| panic!("{}", "value set by constructor"));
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
                src.copied(),
                line.copied(),
                increment.object,
            ))));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(member) = must_rc(decrement.object)
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&must_rc(object_item))
        {
            replacement = Some(alloc_current(Box::new(PreDecrementActionItem::new(
                src.copied(),
                line.copied(),
                decrement.object,
            ))));
        } else {
            let owned_register = alloc_current(clone_id(value));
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
            local_data,
            format!("__register{register_number}"),
            alloc_current(Box::new(temporary.arena_copy())),
        );
        stack.add_to_output(alloc_current(Box::new(TemporaryRegisterMark::new(
            temporary,
        ))));
        return;
    }
    stack.add_to_output(alloc_current(Box::new(set_mem)));
}
