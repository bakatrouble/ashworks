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
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::item_arena::ItemId;
use crate::graph::model::local_data::LocalData;
use crate::graph::translate_stack::TranslateStack;

use super::pop_required;

fn name_string(item: &dyn GraphTargetItem) -> Option<String> {
    if let Some(direct) = item.as_any().downcast_ref::<DirectValueActionItem>() {
        return Some(direct.to_string_no_quotes(&LocalData::empty()));
    }
    if item.is_compile_time() {
        return item.get_result().map(|result| result.to_string_value());
    }
    None
}

fn variables_get(
    local_data: &mut dyn BaseLocalData,
    name: &str,
) -> Option<Box<dyn GraphTargetItem>> {
    let ld = local_data.as_any_mut().downcast_mut::<ActionLocalData>()?;
    ld.variables.borrow().get(name).map(|item| item.clone_box())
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

pub(crate) fn mark_obfuscated(item: &mut dyn GraphTargetItem) {
    if let Some(variable) = item.as_any_mut().downcast_mut::<GetVariableActionItem>() {
        variable.print_obfuscated_name = true;
    }
    if let Some(property) = item.as_any_mut().downcast_mut::<GetPropertyActionItem>() {
        property.use_get_property_function = false;
    }
}

/// Java `ActionGetVariable.translate`.
pub fn translate_get_variable(
    src: Option<crate::graph::item_arena::SourceId>,
    line: Option<crate::graph::item_arena::SourceId>,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
) {
    let (name, name_str) = {
        let name = pop_required(stack);
        let text = name_string(&**crate::graph::unit_arena::must_rc(name));
        (name, text)
    };
    let computed = match &name_str {
        Some(text) => variables_get(local_data, text),
        None => None,
    };
    let is_version = crate::graph::unit_arena::must_rc(name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|item| matches!(&item.value, PushValue::Str(text) if text == "/:$version"));
    if is_version {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            GetVersionActionItem::new(src, line),
        )));
        return;
    }
    let direct_or_get_variable = crate::graph::unit_arena::must_rc(name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some()
        || crate::graph::unit_arena::must_rc(name)
            .as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some();
    if !direct_or_get_variable {
        stack.push(crate::graph::item_arena::alloc_current(Box::new(
            EvalActionItem::new(src, line, crate::graph::item_arena::clone_id(name)),
        )));
        return;
    }
    let mut item = GetVariableActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(name)),
    );
    item.set_computed_value(computed.map(crate::graph::item_arena::alloc_current));
    let simple = name_str.as_ref().is_some_and(|text| {
        matches!(
            text.as_str(),
            "_root" | "_parent" | "_global" | "this" | "super" | "arguments"
        ) || is_level_name(text)
    });
    if simple {
        item.set_simple(true);
    }
    stack.push(crate::graph::item_arena::alloc_current(Box::new(item)));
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
    value: &dyn GraphTargetItem,
    name: &dyn GraphTargetItem,
    src: Option<&crate::graph::item_arena::SourceId>,
    line: Option<&crate::graph::item_arena::SourceId>,
    stack: &mut TranslateStack,
    increment: bool,
) -> bool {
    let object = if increment {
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
    let Some(object) = object else {
        return false;
    };
    // Branch 1: stack top equals the object.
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
    // Branch 2: object is a GetVariable over name.
    let Some(get_var) = object.as_any().downcast_ref::<GetVariableActionItem>() else {
        return false;
    };
    if !crate::graph::item_arena::with_item(get_var.name, |item| {
        item.value_equals(&std::rc::Rc::new(name.clone_box()))
    })
    .unwrap_or_default()
    {
        return false;
    }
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
    true
}

/// Java `ActionSetVariable.translate`.
#[expect(
    clippy::too_many_lines,
    reason = "Java translate body ported as written"
)]
pub fn translate_set_variable(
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
    let name = pop_required(stack);
    let name_str = name_string(&**crate::graph::unit_arena::must_rc(name));
    if let Some(text) = &name_str {
        variables_put(
            local_data,
            text.clone(),
            crate::graph::item_arena::clone_id(value),
        );
    }
    if crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<IncrementActionItem>()
        .is_some()
        && try_post_var(
            &**crate::graph::unit_arena::must_rc(value),
            &**crate::graph::unit_arena::must_rc(name),
            src.as_ref(),
            line.as_ref(),
            stack,
            true,
        )
    {
        return;
    }
    if crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<DecrementActionItem>()
        .is_some()
        && try_post_var(
            &**crate::graph::unit_arena::must_rc(value),
            &**crate::graph::unit_arena::must_rc(name),
            src.as_ref(),
            line.as_ref(),
            stack,
            false,
        )
    {
        return;
    }
    let mut set_var = SetVariableActionItem::new(
        src,
        line,
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(name)),
        crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(value)),
    );
    // Compound-assignment detection.
    #[expect(
        clippy::expect_used,
        reason = "unit arena installed by translate entry points"
    )]
    let mut inside =
        crate::graph::item_arena::with_item(value, |item| item.get_not_coerced_no_dup(value))
            .expect("unit arena installed");
    if let Some(register) = crate::graph::unit_arena::must_rc(inside)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
    {
        inside = crate::graph::item_arena::alloc_current(register.value().clone_box());
    }
    if crate::graph::model::compoundable_binary_op::is_compoundable_binary_op(
        &**crate::graph::unit_arena::must_rc(inside),
    ) && !crate::graph::item_arena::with_item(name, |item| item.has_side_effect())
        .unwrap_or_default()
        && let Some((left, right, operator)) =
            crate::graph::model::compoundable_binary_op::binary_op_sides(
                &**crate::graph::unit_arena::must_rc(inside),
            )
    {
        let matches = if let Some(get_var) = left.as_any().downcast_ref::<GetVariableActionItem>() {
            objects_value_equals(
                &**crate::graph::unit_arena::must_rc(name),
                &**crate::graph::unit_arena::must_rc(get_var.name),
            )
        } else {
            false
        };
        if matches {
            set_var.set_compound_value(Some(crate::graph::item_arena::alloc_current(right)));
            set_var.set_compound_operator(Some(operator));
        }
    }
    // StoreRegister define handling.
    if let Some(register) = crate::graph::unit_arena::must_rc(value)
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        && register.define
    {
        let register_number = register.register.number;
        let inner_value = register.value().clone_box();
        set_var.set_value(crate::graph::item_arena::alloc_current(
            inner_value.clone_box(),
        ));
        let mut replacement: Option<Box<dyn GraphTargetItem>> = None;
        if let Some(increment) = inner_value.as_any().downcast_ref::<IncrementActionItem>()
            && let Some(get_var) = crate::graph::unit_arena::must_rc(increment.object)
                .as_any()
                .downcast_ref::<GetVariableActionItem>()
            && crate::graph::item_arena::with_item(get_var.name, |item| {
                item.value_equals(&std::rc::Rc::new(crate::graph::item_arena::clone_id(name)))
            })
            .unwrap_or_default()
        {
            let mut marked = crate::graph::item_arena::clone_id(increment.object);
            mark_obfuscated(marked.as_mut());
            replacement = Some(Box::new(PreIncrementActionItem::new(src, line, marked)));
        } else if let Some(decrement) = inner_value.as_any().downcast_ref::<DecrementActionItem>()
            && let Some(get_var) = crate::graph::unit_arena::must_rc(decrement.object)
                .as_any()
                .downcast_ref::<GetVariableActionItem>()
            && crate::graph::item_arena::with_item(get_var.name, |item| {
                item.value_equals(&std::rc::Rc::new(crate::graph::item_arena::clone_id(name)))
            })
            .unwrap_or_default()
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
            set_var.set_value(crate::graph::item_arena::alloc_current(owned_register));
        }
        let ret_item = replacement.unwrap_or_else(|| Box::new(set_var));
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
    stack.add_to_output(Box::new(set_var));
}
