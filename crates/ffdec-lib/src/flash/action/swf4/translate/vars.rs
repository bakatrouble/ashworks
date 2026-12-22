// SPDX-License-Identifier: LGPL-3.0-or-later
//! Variable/property translations (Java
//! `ActionGetVariable`, `ActionSetVariable`,
//! `ActionGetProperty`, `ActionSetProperty` long
//! overloads).
//!
//! Documented deviations: see the `translate` module
//! doc (identity branches skipped; SEVERE log lines for
//! invalid property indexes dropped, index defaults
//! to 0 as upstream).

use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::operations::pre_increment_action_item::{
    PreDecrementActionItem, PreIncrementActionItem,
};
use crate::flash::action::model::{
    DecrementActionItem, EvalActionItem, GetPropertyActionItem, GetVariableActionItem,
    GetVersionActionItem, IncrementActionItem, PostDecrementActionItem, PostIncrementActionItem,
    SetTypeActionItem, SetVariableActionItem, StoreRegisterActionItem, TemporaryRegister,
    TemporaryRegisterMark,
};
use crate::flash::action::swf4::push::PushValue;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemId;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;
use crate::graph::item_arena::with_item_mut;
use crate::graph::model::compoundable_binary_op::binary_op_sides;
use crate::graph::model::compoundable_binary_op::is_compoundable_binary_op;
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

fn variables_get(local_data: &mut dyn BaseLocalData, name: &str) -> Option<ItemId> {
    let ld = local_data.as_any_mut().downcast_mut::<ActionLocalData>()?;
    ld.variables.borrow().get(name).copied()
}

pub(crate) fn variables_put(local_data: &mut dyn BaseLocalData, name: String, value: ItemId) {
    if let Some(ld) = local_data.as_any_mut().downcast_mut::<ActionLocalData>() {
        ld.variables.borrow_mut().insert(name, value);
    }
}

pub(crate) fn mark_obfuscated(item: ItemId) {
    with_item_mut(item, |item| {
        if let Some(variable) = item.as_any_mut().downcast_mut::<GetVariableActionItem>() {
            variable.print_obfuscated_name = true;
        }
        if let Some(property) = item.as_any_mut().downcast_mut::<GetPropertyActionItem>() {
            property.use_get_property_function = false;
        }
    });
}

/// Java `ActionGetVariable.translate`.
pub fn translate_get_variable(
    src: Option<SourceId>,
    line: Option<SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
) {
    let (name, name_str) = {
        let name = pop_required(stack);
        let text = name_string(name);
        (name, text)
    };
    let computed = match &name_str {
        Some(text) => variables_get(local_data, text),
        None => None,
    };
    let is_version = must_rc(name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|item| matches!(&item.value, PushValue::Str(text) if text == "/:$version"));
    if is_version {
        stack.push(alloc_current(Box::new(GetVersionActionItem::new(
            src, line,
        ))));
        return;
    }
    let direct_or_get_variable = must_rc(name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some()
        || must_rc(name)
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some();
    if !direct_or_get_variable {
        stack.push(alloc_current(Box::new(EvalActionItem::new(
            src, line, name,
        ))));
        return;
    }
    let mut item = GetVariableActionItem::new(src, line, name);
    item.set_computed_value(computed);
    let simple = name_str.as_ref().is_some_and(|text| {
        matches!(
            text.as_str(),
            "_root" | "_parent" | "_global" | "this" | "super" | "arguments"
        ) || is_level_name(text)
    });
    if simple {
        item.set_simple(true);
    }
    stack.push(alloc_current(Box::new(item)));
}

fn is_level_name(text: &str) -> bool {
    text.strip_prefix("level_")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Post-increment/decrement conversion shared by
/// SetVariable (Java branches 1-2; the Eval/Duplicate
/// identity branch is skipped, see module doc).
/// Returns true when handled.
fn try_post_var(
    value: ItemId,
    name: ItemId,
    src: Option<&SourceId>,
    line: Option<&SourceId>,
    stack: &mut TranslateStack,
    increment: bool,
) -> bool {
    let value_rc = must_rc(value);
    let object = if increment {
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
    let Some(object) = object else {
        return false;
    };
    // Branch 1: stack top equals the object.
    let stack_matches = stack
        .peek_ref_rc()
        .is_some_and(|top| top.value_equals(&must_rc(object)));
    if stack_matches {
        stack.pop();
        mark_obfuscated(object);
        if increment {
            stack.push(alloc_current(Box::new(PostIncrementActionItem::new(
                src.copied(),
                line.copied(),
                object,
            ))));
        } else {
            stack.push(alloc_current(Box::new(PostDecrementActionItem::new(
                src.copied(),
                line.copied(),
                object,
            ))));
        }
        return true;
    }
    // Branch 2: object is a GetVariable over name.
    let object_rc = must_rc(object);
    let Some(get_var) = object_rc.as_any().downcast_ref::<GetVariableActionItem>() else {
        return false;
    };
    if !with_item(get_var.name, |item| item.value_equals(&must_rc(name))).unwrap_or_default() {
        return false;
    }
    mark_obfuscated(object);
    if increment {
        stack.add_to_output(alloc_current(Box::new(PostIncrementActionItem::new(
            src.copied(),
            line.copied(),
            object,
        ))));
    } else {
        stack.add_to_output(alloc_current(Box::new(PostDecrementActionItem::new(
            src.copied(),
            line.copied(),
            object,
        ))));
    }
    true
}

/// Java `ActionSetVariable.translate`.
pub fn translate_set_variable(
    src: Option<SourceId>,
    line: Option<SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    _output: &mut Vec<ItemId>,
) {
    let value_box = pop_required(stack);
    let value_id = value_box;
    let value =
        with_item(value_id, |item| item.get_through_duplicate(value_id)).unwrap_or(value_id);
    let name = pop_required(stack);
    let name_str = name_string(name);
    if let Some(text) = &name_str {
        variables_put(local_data, text.clone(), value);
    }
    if must_rc(value)
        .as_any()
        .downcast_ref::<IncrementActionItem>()
        .is_some()
        && try_post_var(value, name, src.as_ref(), line.as_ref(), stack, true)
    {
        return;
    }
    if must_rc(value)
        .as_any()
        .downcast_ref::<DecrementActionItem>()
        .is_some()
        && try_post_var(value, name, src.as_ref(), line.as_ref(), stack, false)
    {
        return;
    }
    let mut set_var = SetVariableActionItem::new(src, line, name, value);
    // Compound-assignment detection.

    let mut inside = must_with_item(value, |item| item.get_not_coerced_no_dup(value));
    if let Some(register) = must_rc(inside)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
    {
        inside = GraphTargetItem::base(register).value_required();
    }
    if is_compoundable_binary_op(inside)
        && !with_item(name, |item| item.has_side_effect()).unwrap_or_default()
        && let Some((left, right, operator)) = binary_op_sides(inside)
    {
        let left_rc = must_rc(left);
        let matches =
            if let Some(get_var) = left_rc.as_any().downcast_ref::<GetVariableActionItem>() {
                objects_value_equals(name, get_var.name)
            } else {
                false
            };
        if matches {
            set_var.set_compound_value(Some(right));
            set_var.set_compound_operator(Some(operator));
        }
    }
    // StoreRegister define handling.
    let set_var =
        match translate_set_variable_register(value, name, src, line, set_var, local_data, stack) {
            Ok(()) => return,
            Err(set_var) => *set_var,
        };
    stack.add_to_output(alloc_current(Box::new(set_var)));
}

/// StoreRegister-define phase of
/// [`translate_set_variable`]; `Err` carries the
/// untouched set-var item when not applicable.
fn translate_set_variable_register(
    value: ItemId,
    name: ItemId,
    src: Option<SourceId>,
    line: Option<SourceId>,
    mut set_var: SetVariableActionItem,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
) -> Result<(), Box<SetVariableActionItem>> {
    let value_rc = must_rc(value);
    let Some(register) = value_rc
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        .filter(|register| register.define)
    else {
        return Err(Box::new(set_var));
    };
    let register_number = register.register.number;
    let inner_value = register.value();
    let inner_value_id = GraphTargetItem::base(register).value_required();
    set_var.set_value(inner_value_id);
    let mut replacement: Option<ItemId> = None;
    if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
        && let Some(get_var) = must_rc(increment.object)
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
        && with_item(get_var.name, |item| item.value_equals(&must_rc(name))).unwrap_or_default()
    {
        mark_obfuscated(increment.object);
        replacement = Some(alloc_current(Box::new(PreIncrementActionItem::new(
            src,
            line,
            increment.object,
        ))));
    } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
        && let Some(get_var) = must_rc(decrement.object)
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
        && with_item(get_var.name, |item| item.value_equals(&must_rc(name))).unwrap_or_default()
    {
        mark_obfuscated(decrement.object);
        replacement = Some(alloc_current(Box::new(PreDecrementActionItem::new(
            src,
            line,
            decrement.object,
        ))));
    } else {
        let owned_register = alloc_current(clone_id(value));
        with_item_mut(owned_register, |item| {
            if let Some(item) = item.as_any_mut().downcast_mut::<StoreRegisterActionItem>() {
                item.temporary = true;
            }
        });
        set_var.set_value(owned_register);
    }
    let ret_item = replacement.unwrap_or_else(|| alloc_current(Box::new(set_var)));
    let temporary = TemporaryRegister::new(register_number, ret_item);
    variables_put(
        local_data,
        format!("__register{register_number}"),
        alloc_current(Box::new(temporary.arena_copy())),
    );
    stack.add_to_output(alloc_current(Box::new(TemporaryRegisterMark::new(
        temporary,
    ))));
    Ok(())
}
