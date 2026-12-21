// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSetMember` inner body split from `vars`
//! for the layout limit.

use std::rc::Rc;

use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, GetMemberActionItem, IncrementActionItem, PostDecrementActionItem,
    PostIncrementActionItem, SetMemberActionItem, SetTypeActionItem, StoreRegisterActionItem,
    TemporaryRegister, TemporaryRegisterMark,
};
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::vars::{cleanup_temp, variables_put};

#[expect(clippy::too_many_lines, reason = "Java try body ported as written")]
#[expect(clippy::too_many_arguments, reason = "mirrors the Java statics")]
pub(super) fn handle_set_member_inner(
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
                        crate::graph::item_arena::clone_id(gm.object),
                        crate::graph::item_arena::clone_id(gm.member_name),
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
                        crate::graph::item_arena::clone_id(gm.object),
                        crate::graph::item_arena::clone_id(gm.member_name),
                        gm.clone(),
                    )
                })
        };
        if let Some((member_object, member_name_clone, get_member)) = member
            && member_object
                .get_through_duplicate()
                .value_equals(object.get_through_duplicate().as_ref())
            && crate::graph::item_arena::with_item(get_member.member_name, |item| {
                item.item_equals(member_name)
            })
            .unwrap_or_default()
        {
            let mut rebuilt = GetMemberActionItem::new(
                src.cloned(),
                line.cloned(),
                crate::graph::item_arena::alloc_current(member_object.get_through_duplicate()),
                crate::graph::item_arena::alloc_current(member_name_clone),
            );
            rebuilt.print_obfuscated_member_name = get_member.print_obfuscated_member_name;
            rebuilt.is_getter = get_member.is_getter;
            cleanup_temp(
                &**crate::graph::unit_arena::must_rc(rebuilt.object),
                object,
                output,
                stack,
            );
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
        crate::graph::item_arena::alloc_current(object.clone_box()),
        crate::graph::item_arena::alloc_current(member_name.clone_box()),
        crate::graph::item_arena::alloc_current(value.clone_box()),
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
            crate::graph::item_arena::with_item(get_member.object, |item| {
                item.get_through_duplicate()
            })
            .unwrap_or_else(|| crate::graph::item_arena::clone_id(get_member.object))
            .as_ref(),
        )
        && objects_value_equals(
            member_name,
            &**crate::graph::unit_arena::must_rc(get_member.member_name),
        )
    {
        cleanup_temp(
            object,
            &**crate::graph::unit_arena::must_rc(get_member.object),
            output,
            stack,
        );
        set_mem.set_compound_value(Some(crate::graph::item_arena::alloc_current(right)));
        set_mem.set_compound_operator(Some(operator));
        set_mem.object = crate::graph::item_arena::alloc_current(object.get_through_duplicate());
    }
    // StoreRegister define handling.
    if let Some(register) = value.as_any().downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value().clone_box();
        set_mem.set_value(crate::graph::item_arena::alloc_current(
            inner_value.clone_box(),
        ));
        let object_item = set_mem.get_object();
        let mut replacement: Option<Box<dyn GraphTargetItem>> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(member) = increment
                .object
                .as_any()
                .downcast_ref::<GetMemberActionItem>()
            && member.value_equals(&**crate::graph::unit_arena::must_rc(object_item))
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
            && member.value_equals(&**crate::graph::unit_arena::must_rc(object_item))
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
            set_mem.set_value(crate::graph::item_arena::alloc_current(owned_register));
        }
        let ret_item = replacement.unwrap_or_else(|| Box::new(set_mem));
        let temporary = TemporaryRegister::new(
            register_number,
            crate::graph::item_arena::alloc_current(ret_item),
        );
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
