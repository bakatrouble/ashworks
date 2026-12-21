// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionStoreRegister`, `ActionPushDuplicate`
//! and `ActionStackSwap` translates (split of `vars`
//! for the <400-line layout limit). See the `translate`
//! module doc for deviations.

use crate::flash::action::action::Action;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::{
    DecrementActionItem, IncrementActionItem, PostDecrementActionItem, PostIncrementActionItem,
    SetTypeActionItem, StoreRegisterActionItem, TemporaryRegister,
};
use crate::flash::action::swf4::push::RegisterNumber;
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::item_arena::ItemId;
use crate::graph::model::any_item::AnyItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::translate_stack::TranslateStack;

use super::line_of;
use super::vars::variables_put;

/// Java `ActionStoreRegister.translate`.
#[expect(
    clippy::too_many_lines,
    reason = "Java translate body ported as written"
)]
pub fn store_register(
    action: &dyn Action,
    register_number: i32,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let src = super::src_of(action);
    let line = line_of(local_data);
    let mut value = pop_required(stack);
    let mut register = RegisterNumber::new(register_number);
    let (reg_name, had_temporary) =
        match local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
            Some(ld) => {
                let name = ld.reg_names.borrow().get(&register_number).cloned();
                let key = format!("__register{register_number}");
                let had = ld.variables.borrow().get(&key).is_some_and(|item| {
                    item.as_any().downcast_ref::<TemporaryRegister>().is_some()
                });
                (name, had)
            }
            None => (None, false),
        };
    if let Some(name) = reg_name.clone() {
        register.name = Some(name);
    }
    if let Some(src_rc) = src.clone() {
        value
            .get_more_src()
            .push(GraphSourceItemPos::new(src_rc, 0));
    }
    let key = format!("__register{register_number}");
    if had_temporary && let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        ld.variables.borrow_mut().remove(&key);
    }
    let stored_exists = match local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        Some(ld) => ld.variables.borrow().contains_key(&key),
        None => false,
    };
    let mut define = !stored_exists;
    if reg_name.is_some() {
        define = false;
    }
    if let Some(temporary) = value.as_any().downcast_ref::<TemporaryRegister>() {
        value = temporary.value().clone_box();
    }
    variables_put(local_data, key.clone(), value.clone_box());
    // Same-register shortcuts.
    let same_direct_register = value
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|item| {
            matches!(&item.value, crate::flash::action::swf4::push::PushValue::Register(reg) if reg.number == register_number)
        });
    if same_direct_register {
        stack.push(value);
        return;
    }
    let same_store_register = value
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        .is_some_and(|item| item.register.number == register_number);
    if same_store_register {
        stack.push(value);
        return;
    }
    // Post-increment/decrement conversions.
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
                stack.push(Box::new(PostIncrementActionItem::new(
                    src.clone(),
                    line.clone(),
                    crate::graph::item_arena::alloc_current(operand),
                )));
            } else {
                stack.push(Box::new(PostDecrementActionItem::new(
                    src.clone(),
                    line.clone(),
                    crate::graph::item_arena::alloc_current(operand),
                )));
            }
            stack.push(Box::new(AnyItem::new()));
            return;
        }
    }
    if value
        .as_any()
        .downcast_ref::<crate::flash::action::model::EnumeratedValueActionItem>()
        .is_some()
        && let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>()
    {
        ld.variables.borrow_mut().remove(&key);
    }
    let mut ret = StoreRegisterActionItem::new(
        src.clone(),
        line.clone(),
        register,
        crate::graph::item_arena::alloc_current(value.clone_box()),
        define,
    );
    // Compound detection (left side is this register).
    let inside =
        value.get_not_coerced_no_dup(crate::graph::item_arena::alloc_current(value.clone_box()));
    if crate::graph::model::compoundable_binary_op::is_compoundable_binary_op(&**crate::graph::unit_arena::must_rc(inside))
        && let Some((left, right, operator)) =
            crate::graph::model::compoundable_binary_op::binary_op_sides(&**crate::graph::unit_arena::must_rc(inside))
        && left
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(|item| {
                matches!(&item.value, crate::flash::action::swf4::push::PushValue::Register(reg) if reg.number == register_number)
            })
    {
        ret.set_compound_value(Some(crate::graph::item_arena::alloc_current(right)));
        ret.set_compound_operator(Some(operator));
    }
    stack.push(Box::new(ret));
}

/// Java `ActionPushDuplicate.translate`.
pub fn push_duplicate(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src = super::src_of(action);
    let line = line_of(local_data);
    let value = pop_required(stack);
    let simple = value.is_simple_value();
    if simple {
        let cloned = value.clone_box();
        stack.push(value);
        stack.push(cloned);
        return;
    }
    let temp = if let Some(existing) = temp_index_of(value.as_ref()) {
        stack.push(value.clone_box());
        existing
    } else {
        let temp = {
            let max = local_data.max_temp_index();
            let next = max.get_val() + 1;
            max.set_val(next);
            next
        };
        stack.finish_block(output);
        stack.add_to_output(Box::new(SetTemporaryItem::new(
            Some(ActionGraphTargetDialect::instance()),
            src.clone(),
            line.clone(),
            crate::graph::item_arena::alloc_current(value.clone_box()),
            temp,
            "dup",
            2,
        )));
        stack.finish_block(output);
        stack.push(Box::new(DuplicateSourceItem::new(
            Some(ActionGraphTargetDialect::instance()),
            src.clone(),
            line.clone(),
            crate::graph::item_arena::alloc_current(value.clone_box()),
            temp,
        )));
        temp
    };
    stack.push(Box::new(DuplicateItem::new(
        Some(ActionGraphTargetDialect::instance()),
        src,
        line,
        crate::graph::item_arena::alloc_current(value),
        temp,
    )));
}

/// Java `ActionStackSwap.translate`.
pub fn stack_swap(
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src = super::src_of(action);
    let line = line_of(local_data);
    let mut o1 = pop_required(stack);
    let mut o2 = pop_required(stack);
    let simple_branch = (o1.is_simple_value()
        && o1.as_any().downcast_ref::<DuplicateItem>().is_none())
        || (o2.is_simple_value() && o2.as_any().downcast_ref::<DuplicateItem>().is_none());
    let temp_branch = o2.as_any().downcast_ref::<TemporaryItem>().is_some()
        || o2.as_any().downcast_ref::<DuplicateItem>().is_some()
        || o2.as_any().downcast_ref::<DuplicateSourceItem>().is_some();
    if simple_branch || temp_branch {
        if simple_branch && let Some(src_rc) = src.clone() {
            for item in [&mut o1, &mut o2] {
                item.get_more_src()
                    .push(GraphSourceItemPos::new(src_rc.clone(), 0));
            }
        }
        stack.push(o1);
        stack.push(o2);
        return;
    }
    let temp = {
        let max = local_data.max_temp_index();
        let next = max.get_val() + 1;
        max.set_val(next);
        next
    };
    stack.finish_block(output);
    stack.add_to_output(Box::new(SetTemporaryItem::new(
        Some(ActionGraphTargetDialect::instance()),
        src.clone(),
        line.clone(),
        crate::graph::item_arena::alloc_current(o2.clone_box()),
        temp,
        "swap",
        1,
    )));
    stack.push(o1);
    stack.push(Box::new(TemporaryItem::new(
        Some(ActionGraphTargetDialect::instance()),
        src,
        line,
        crate::graph::item_arena::alloc_current(o2),
        temp,
    )));
    stack.finish_block(output);
}
