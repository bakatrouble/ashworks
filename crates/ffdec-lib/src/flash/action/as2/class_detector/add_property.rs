// SPDX-License-Identifier: LGPL-3.0-or-later
//! `addProperty` handling of the trait loop in
//! `ActionScript2ClassDetector.checkClassContent` (Java
//! inline `CallMethodActionItem` branch): marks
//! `__get__`/`__set__` trait functions and runs the
//! setter cleanup.

use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::clauses::class_action_item::ClassTraitEntry;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::graph::model::script_end_item::ScriptEndItem;

use super::content::ClassContentState;
use super::path::{get_as_register_num, get_as_string};
use super::{
    AssertException, DetectorResult, null_undefined_returns_descendants, simple_class_name,
};

/// Flow of `addProperty` handling (Java `continue`
/// points of the loop body).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AddPropertyFlow {
    /// Fall through to the loop bottom.
    Proceed,
    /// Java `continue` (getter/setter name mismatch).
    SkipItem,
}

pub(super) fn handle_call_method(
    cm: &CallMethodActionItem,
    state: &ClassContentState,
    traits: &mut Vec<ClassTraitEntry>,
) -> DetectorResult<AddPropertyFlow> {
    let push_method_name = get_as_string(cm.method_name.as_ref(), "push methodName")?;
    if push_method_name != "addProperty" {
        return Err(AssertException::new(&format!(
            "unknown push method name: {push_method_name}"
        )));
    }
    let rnum_object =
        get_as_register_num(cm.script_object.as_ref(), "addProperty not on register")?;
    if rnum_object != state.instance_reg && rnum_object != state.class_reg {
        return Err(AssertException::new(&format!(
            "unexpected addProperty object register {rnum_object}"
        )));
    }
    if cm.arguments.len() != 3 {
        return Err(AssertException::new(&format!(
            "invalid number of arguments to addProperty: {}",
            cm.arguments.len()
        )));
    }
    let property_name_str = get_as_string(cm.arguments[0].as_ref(), "propertyName")?;
    let getter_arg = cm.arguments[1].clone_box();
    let setter_arg = cm.arguments[2].clone_box();

    if let Some(getter_member) = getter_arg.as_any().downcast_ref::<GetMemberActionItem>() {
        let reg_id =
            get_as_register_num(getter_member.object.as_ref(), "getter member not register")?;
        if rnum_object != reg_id {
            return Err(AssertException::new(&format!(
                "getter register does not match property register {reg_id} <=> {rnum_object}"
            )));
        }
        let getter_name_str =
            get_as_string(getter_member.member_name.as_ref(), "getter memberName")?;
        if getter_name_str != format!("__get__{property_name_str}") {
            return Ok(AddPropertyFlow::SkipItem);
        }
        mark_getter_setter(traits, &getter_name_str, true);
    } else if let Some(getter_func) = getter_arg.as_any().downcast_ref::<FunctionActionItem>() {
        if !(getter_func.actions.is_empty()
            && getter_func.function_name.is_empty()
            && getter_func.param_names.is_empty())
        {
            return Err(AssertException::new(&format!(
                "unexpected getter value for property {property_name_str}"
            )));
        }
        // Empty getter: accepted, nothing to mark.
    } else {
        return Err(AssertException::new(&format!(
            "unexpected getter value for property {}: {}",
            property_name_str,
            simple_class_name(getter_arg.as_ref())
        )));
    }

    if let Some(setter_member) = setter_arg.as_any().downcast_ref::<GetMemberActionItem>() {
        let reg_id = get_as_register_num(setter_member.object.as_ref(), "setter member")?;
        if rnum_object != reg_id {
            return Err(AssertException::new(&format!(
                "setter register does not match property register {reg_id} <=> {rnum_object}"
            )));
        }
        let setter_name_str =
            get_as_string(setter_member.member_name.as_ref(), "setter memberNAme")?;
        if setter_name_str != format!("__set__{property_name_str}") {
            return Ok(AddPropertyFlow::SkipItem);
        }
        mark_getter_setter(traits, &setter_name_str, false);
    } else if let Some(setter_func) = setter_arg.as_any().downcast_ref::<FunctionActionItem>() {
        if !(setter_func.actions.is_empty()
            && setter_func.function_name.is_empty()
            && setter_func.param_names.is_empty())
        {
            return Err(AssertException::new(&format!(
                "unexpected getter value for property {property_name_str}"
            )));
        }
        // Empty setter: accepted, nothing to mark.
    } else {
        return Err(AssertException::new(&format!(
            "unexpected setter value for property {}: {}",
            property_name_str,
            simple_class_name(setter_arg.as_ref())
        )));
    }
    Ok(AddPropertyFlow::Proceed)
}

/// Marks the trait function for `__get__X`/`__set__X`
/// (Java trait scans; setter `DECOMPILE_GET_SET` cleanup
/// included).
fn mark_getter_setter(traits: &mut [ClassTraitEntry], wanted_name: &str, is_getter: bool) {
    for (key, value) in traits.iter_mut() {
        let Some(dv) = key.as_any().downcast_ref::<DirectValueActionItem>() else {
            continue;
        };
        if !dv.is_string() {
            continue;
        }
        // Java compares against trait key toString()
        // (= getResult() string form, the raw string).
        if dv.get_as_string().as_deref() != Some(wanted_name) {
            continue;
        }
        let Some(func) = value
            .as_mut()
            .and_then(|v| v.as_any_mut().downcast_mut::<FunctionActionItem>())
        else {
            continue;
        };
        if is_getter {
            func.is_getter = true;
        } else {
            func.is_setter = true;
            if crate::flash::action::model::function_action_item::DECOMPILE_GET_SET {
                cleanup_setter_function(func);
            }
        }
    }
}

/// Setter cleanup (Java inline block): null undefined
/// returns in descendants, then drop the trailing
/// getter return (after an optional trailing
/// `ScriptEndItem`).
fn cleanup_setter_function(func: &mut FunctionActionItem) {
    null_undefined_returns_descendants(&mut func.actions);
    if func.actions.is_empty() {
        return;
    }
    let mut pos = func.actions.len() - 1;
    if func.actions[pos]
        .as_any()
        .downcast_ref::<ScriptEndItem>()
        .is_some()
    {
        if pos == 0 {
            return;
        }
        pos -= 1;
    }
    let is_getter_return = func.actions[pos]
        .as_any()
        .downcast_ref::<crate::flash::action::model::exit_items::ReturnActionItem>()
        .and_then(|ret| ret.value())
        .and_then(|value| value.as_any().downcast_ref::<GetMemberActionItem>())
        .is_some_and(|gm| gm.is_getter);
    if is_getter_return {
        func.actions.remove(pos);
    }
}
