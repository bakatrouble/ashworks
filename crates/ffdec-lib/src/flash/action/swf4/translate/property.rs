// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionGetProperty.translate` and
//! `ActionSetProperty.translate` (long overloads).
//! See the `translate` module doc for deviations.

use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, GetPropertyActionItem, IncrementActionItem, PostDecrementActionItem,
    PostIncrementActionItem, SetPropertyActionItem, SetTypeActionItem, StoreRegisterActionItem,
    TemporaryRegister, TemporaryRegisterMark,
};
use crate::flash::action::swf4::push::PushValue;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;
use super::vars::{mark_obfuscated, variables_put};
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;

/// Property index resolution (Java `ActionGetProperty`
/// inline code; the SEVERE log lines are dropped).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Java (int) Math.round(...) cast truncates the same way"
)]
pub fn property_index(item: &dyn GraphTargetItem) -> i32 {
    let Some(direct) = item.as_any().downcast_ref::<DirectValueActionItem>() else {
        return 0;
    };
    match &direct.value {
        PushValue::Int(value) => {
            i32::try_from(*value).unwrap_or(if *value < 0 { i32::MIN } else { i32::MAX })
        }
        PushValue::Double(value) => value.round() as i32,
        PushValue::Float(value) => value.round() as i32,
        _ if direct.is_string() => direct.java_to_string().trim().parse::<i32>().unwrap_or(0),
        _ => 0,
    }
}

/// Java `ActionGetProperty.translate`.
pub fn translate_get_property(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
) {
    let index = pop_required(stack);
    let target = pop_required(stack);
    let index_int = property_index(&**crate::graph::unit_arena::must_rc(index));
    stack.push(crate::graph::item_arena::alloc_current(Box::new(
        GetPropertyActionItem::new(
            src,
            line,
            crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(target)),
            index_int,
        ),
    )));
}

/// Post-increment/decrement conversion for SetProperty
/// (Java branches; returns true when handled).
fn try_post_property(
    value: &dyn GraphTargetItem,
    target: &dyn GraphTargetItem,
    index_int: i32,
    src: Option<&crate::graph::item_arena::SourceId>,
    line: Option<&crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    increment: bool,
) -> bool {
    let through =
        value.get_through_duplicate(crate::graph::item_arena::alloc_current(value.clone_box()));
    let object = if increment {
        crate::graph::unit_arena::must_rc(through)
            .as_any()
            .downcast_ref::<IncrementActionItem>()
            .map(|item| crate::graph::item_arena::clone_id(item.object))
    } else {
        crate::graph::unit_arena::must_rc(through)
            .as_any()
            .downcast_ref::<DecrementActionItem>()
            .map(|item| crate::graph::item_arena::clone_id(item.object))
    };
    let Some(object) = object else {
        return false;
    };
    let stack_matches = stack
        .peek_ref_rc()
        .is_some_and(|top| top.value_equals(&std::rc::Rc::new(object.clone_box())));
    if stack_matches {
        stack.pop();
        let mut marked = object;
        mark_obfuscated(marked.as_mut());
        if increment {
            stack.push(crate::graph::item_arena::alloc_current(Box::new(
                PostIncrementActionItem::new(
                    src.copied(),
                    line.copied(),
                    crate::graph::item_arena::alloc_current(marked),
                ),
            )));
        } else {
            stack.push(crate::graph::item_arena::alloc_current(Box::new(
                PostDecrementActionItem::new(
                    src.copied(),
                    line.copied(),
                    crate::graph::item_arena::alloc_current(marked),
                ),
            )));
        }
        return true;
    }
    if let Some(property) = object.as_any().downcast_ref::<GetPropertyActionItem>()
        && crate::graph::item_arena::with_item(property.target, |item| {
            item.value_equals(&std::rc::Rc::new(target.clone_box()))
        })
        .unwrap_or_default()
        && property.property_index == index_int
    {
        let mut marked = object;
        mark_obfuscated(marked.as_mut());
        if increment {
            stack.add_to_output(Box::new(PostIncrementActionItem::new(
                src.copied(),
                line.copied(),
                crate::graph::item_arena::alloc_current(marked),
            )));
        } else {
            stack.add_to_output(Box::new(PostDecrementActionItem::new(
                src.copied(),
                line.copied(),
                crate::graph::item_arena::alloc_current(marked),
            )));
        }
        return true;
    }
    false
}

/// Java `ActionSetProperty.translate`.
#[expect(
    clippy::too_many_lines,
    reason = "Java translate body ported as written"
)]
pub fn translate_set_property(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let value_box = pop_required(stack);
    let value_id =
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value_box));
    let value =
        crate::graph::item_arena::with_item(value_id, |item| item.get_through_duplicate(value_id))
            .unwrap_or(value_id);
    let index_box = pop_required(stack);
    let index_id =
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(index_box));
    let index =
        crate::graph::item_arena::with_item(index_id, |item| item.get_through_duplicate(index_id))
            .unwrap_or(index_id);
    let target_box = pop_required(stack);
    let target_id =
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(target_box));
    let target = crate::graph::item_arena::with_item(target_id, |item| {
        item.get_through_duplicate(target_id)
    })
    .unwrap_or(target_id);
    let index_int = property_index(&**crate::graph::unit_arena::must_rc(index));
    if try_post_property(
        &**crate::graph::unit_arena::must_rc(value),
        &**crate::graph::unit_arena::must_rc(target),
        index_int,
        src.as_ref(),
        line.as_ref(),
        stack,
        true,
    ) {
        return;
    }
    if try_post_property(
        &**crate::graph::unit_arena::must_rc(value),
        &**crate::graph::unit_arena::must_rc(target),
        index_int,
        src.as_ref(),
        line.as_ref(),
        stack,
        false,
    ) {
        return;
    }
    let mut set_property = SetPropertyActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(target)),
        index_int,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
    );
    if let Some(register) = crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value().clone_box();
        set_property.set_value(crate::graph::item_arena::alloc_current(
            inner_value.clone_box(),
        ));
        let object_item = set_property.get_object();
        let mut replacement: Option<Box<dyn GraphTargetItem>> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(property) = crate::graph::unit_arena::must_rc(increment.object)
                .as_any()
                .downcast_ref::<GetPropertyActionItem>()
            && property.value_equals(&crate::graph::unit_arena::must_rc(object_item))
        {
            let mut marked = crate::graph::item_arena::clone_id(increment.object);
            mark_obfuscated(marked.as_mut());
            replacement = Some(Box::new(PreIncrementActionItem::new(src, line, marked)));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(property) = crate::graph::unit_arena::must_rc(decrement.object)
                .as_any()
                .downcast_ref::<GetPropertyActionItem>()
            && property.value_equals(&crate::graph::unit_arena::must_rc(object_item))
        {
            let mut marked = crate::graph::item_arena::clone_id(decrement.object);
            mark_obfuscated(marked.as_mut());
            replacement = Some(Box::new(PreDecrementActionItem::new(src, line, marked)));
        } else {
            let mut owned_register = crate::graph::item_arena::clone_id(value);
            if let Some(item) = owned_register
                .as_any_mut()
                .downcast_mut::<StoreRegisterActionItem>()
            {
                item.temporary = true;
            }
            set_property.set_value(crate::graph::item_arena::alloc_current(owned_register));
        }
        let ret_item = replacement.unwrap_or_else(|| Box::new(set_property));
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
    stack.add_to_output(Box::new(set_property));
}
