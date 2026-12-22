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

#[expect(clippy::too_many_lines, reason = "Java try body ported as written")]
#[expect(clippy::too_many_arguments, reason = "mirrors the Java statics")]
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
pub(super) fn handle_set_member_inner(
    setter: bool,
    value: crate::graph::item_arena::ItemId,
    member_name: crate::graph::item_arena::ItemId,
    object: crate::graph::item_arena::ItemId,
    src: Option<&crate::graph::item_arena::SourceId>,
    line: Option<&crate::graph::item_arena::SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let value_rc = crate::graph::unit_arena::must_rc(value);
    let object_rc = crate::graph::unit_arena::must_rc(object);
    let member_name_rc = crate::graph::unit_arena::must_rc(member_name);
    // Member-object increment branches.
    for increment in [true, false] {
        let member = if increment {
            value_rc
                .as_any()
                .downcast_ref::<IncrementActionItem>()
                .and_then(|item| {
                    let rc = crate::graph::unit_arena::must_rc(item.object);
                    rc.as_any()
                        .downcast_ref::<GetMemberActionItem>()
                        .map(crate::flash::action::model::get_member_action_item::GetMemberActionItem::arena_copy)
                })
                .map(|gm| (gm.object, gm.member_name, gm.arena_copy()))
        } else {
            value_rc
                .as_any()
                .downcast_ref::<DecrementActionItem>()
                .and_then(|item| {
                    let rc = crate::graph::unit_arena::must_rc(item.object);
                    rc.as_any()
                        .downcast_ref::<GetMemberActionItem>()
                        .map(crate::flash::action::model::get_member_action_item::GetMemberActionItem::arena_copy)
                })
                .map(|gm| (gm.object, gm.member_name, gm.arena_copy()))
        };
        if let Some((member_object, member_name_clone, get_member)) = member
            && crate::graph::item_arena::with_item(
                crate::graph::item_arena::with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                })
                .expect("unit arena installed"),
                |item| {
                    item.value_equals(&crate::graph::unit_arena::must_rc(
                        crate::graph::item_arena::with_item(object, |item| {
                            item.get_through_duplicate(object)
                        })
                        .expect("unit arena installed"),
                    ))
                },
            )
            .unwrap_or_default()
            && crate::graph::item_arena::with_item(get_member.member_name, |item| {
                item.item_equals(&member_name_rc)
            })
            .unwrap_or_default()
        {
            let mut rebuilt = GetMemberActionItem::new(
                src.copied(),
                line.copied(),
                crate::graph::item_arena::with_item(member_object, |item| {
                    item.get_through_duplicate(member_object)
                })
                .expect("unit arena installed"),
                member_name_clone,
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(rebuilt.object, object, output, stack);
            let rebuilt_id = crate::graph::item_arena::alloc_current(Box::new(rebuilt));
            let through = crate::graph::item_arena::with_item(rebuilt_id, |item| {
                item.get_through_duplicate(rebuilt_id)
            })
            .expect("unit arena installed");
            if increment {
                if setter {
                    stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                        PreIncrementActionItem::new(src.copied(), line.copied(), through),
                    )));
                } else {
                    stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                        PostIncrementActionItem::new(src.copied(), line.copied(), through),
                    )));
                }
            } else if setter {
                stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                    PreDecrementActionItem::new(src.copied(), line.copied(), through),
                )));
            } else {
                stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
                    PostDecrementActionItem::new(src.copied(), line.copied(), through),
                )));
            }
            return;
        }
    }
    let mut set_mem =
        SetMemberActionItem::new(src.copied(), line.copied(), object, member_name, value);
    set_mem.is_setter = setter;
    // Compound detection.
    let mut inside =
        crate::graph::item_arena::with_item(value, |item| item.get_not_coerced_no_dup(value))
            .expect("unit arena installed");
    if let Some(register) = crate::graph::unit_arena::must_rc(inside)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
    {
        inside = crate::graph::graph_target_item::GraphTargetItem::base(register)
            .value
            .expect("value set by constructor");
    }
    if crate::graph::model::compoundable_binary_op::is_compoundable_binary_op(
        &**crate::graph::unit_arena::must_rc(inside),
    ) && !object_rc.has_side_effect()
        && !member_name_rc.has_side_effect()
        && let Some((left, right, operator)) =
            crate::graph::model::compoundable_binary_op::binary_op_sides(
                &**crate::graph::unit_arena::must_rc(inside),
            )
        && let Some(get_member) = crate::graph::item_arena::with_item(left, |item| {
            item.as_any().downcast_ref::<GetMemberActionItem>().map(
            crate::flash::action::model::get_member_action_item::GetMemberActionItem::arena_copy,
        )
        })
        .flatten()
        && objects_value_equals(
            crate::graph::item_arena::with_item(object, |item| item.get_through_duplicate(object))
                .expect("unit arena installed"),
            crate::graph::item_arena::with_item(get_member.object, |item| {
                item.get_through_duplicate(get_member.object)
            })
            .unwrap_or(get_member.object),
        )
        && objects_value_equals(member_name, get_member.member_name)
    {
        cleanup_temp(object, get_member.object, output, stack);
        set_mem.set_compound_value(Some(right));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object =
            crate::graph::item_arena::with_item(object, |item| item.get_through_duplicate(object))
                .expect("unit arena installed");
    }
    // StoreRegister define handling.
    if let Some(register) = value_rc.as_any().downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value();
        let inner_value_id = crate::graph::graph_target_item::GraphTargetItem::base(register)
            .value
            .expect("value set by constructor");
        set_mem.set_value(inner_value_id);
        let object_item = set_mem.get_object();
        let mut replacement: Option<crate::graph::item_arena::ItemId> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(member) = crate::graph::unit_arena::must_rc(increment.object)
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&crate::graph::unit_arena::must_rc(object_item))
        {
            replacement = Some(crate::graph::item_arena::alloc_current(Box::new(
                PreIncrementActionItem::new(src.copied(), line.copied(), increment.object),
            )));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(member) = crate::graph::unit_arena::must_rc(decrement.object)
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&crate::graph::unit_arena::must_rc(object_item))
        {
            replacement = Some(crate::graph::item_arena::alloc_current(Box::new(
                PreDecrementActionItem::new(src.copied(), line.copied(), decrement.object),
            )));
        } else {
            let owned_register =
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value));
            crate::graph::item_arena::with_item_mut(owned_register, |item| {
                if let Some(item) = item.as_any_mut().downcast_mut::<StoreRegisterActionItem>() {
                    item.temporary = true;
                }
            });
            set_mem.set_value(owned_register);
        }
        let ret_item = replacement
            .unwrap_or_else(|| crate::graph::item_arena::alloc_current(Box::new(set_mem)));
        let temporary = TemporaryRegister::new(register_number, ret_item);
        variables_put(
            local_data,
            format!("__register{register_number}"),
            crate::graph::item_arena::alloc_current(Box::new(temporary.arena_copy())),
        );
        stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(
            TemporaryRegisterMark::new(temporary),
        )));
        return;
    }
    stack.add_to_output(crate::graph::item_arena::alloc_current(Box::new(set_mem)));
}
