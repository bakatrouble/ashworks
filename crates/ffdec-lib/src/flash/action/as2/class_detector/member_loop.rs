// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait collection loop of
//! `ActionScript2ClassDetector.checkClassContent` (Java
//! `loopsetmembers`): folds set-member / addProperty /
//! ASSetPropFlags commands into class traits, handling
//! the interface shape inline.

use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::clauses::class_action_item::ClassTraitEntry;
use crate::flash::action::model::clauses::interface_action_item::InterfaceActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::extends_implements_items::ImplementsOpActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::add_property::{AddPropertyFlow, handle_call_method};
use super::content::{ClassContentState, remove_pop_after, replace_command_range};
use super::initializer::get_sequenced_static_initializer;
use super::path::{
    get_as_string, get_members_path, get_set_members_path, get_without_global, new_to_get_member,
    set_member_to_get_member,
};
use super::{AssertException, DetectorResult, simple_class_name};

/// Outcome of the trait loop (Java early `return true`
/// points of `checkClassContent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LoopOutcome {
    /// Loop consumed the parts; class assembly continues.
    Finished,
    /// An interface was detected and spliced into the
    /// commands; detection is done.
    InterfaceDone,
}

#[allow(clippy::too_many_arguments, reason = "mirrors the Java locals")]
pub(super) fn run_traits_loop(
    parts: &[Box<dyn GraphTargetItem>],
    parts_pos: &mut usize,
    state: &mut ClassContentState,
    traits: &mut Vec<ClassTraitEntry>,
    traits_static: &mut Vec<bool>,
    commands_start_pos: usize,
    commands_end_pos: usize,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    class_name_path: &[String],
) -> DetectorResult<LoopOutcome> {
    while *parts_pos < parts.len() {
        let mut item = fetch_loop_item(parts, *parts_pos)?;
        if item.as_any().downcast_ref::<SetTemporaryItem>().is_some()
            && let Some((index, synthesized)) =
                get_sequenced_static_initializer(parts, *parts_pos, state.class_reg)
        {
            *parts_pos = index;
            item = Box::new(*synthesized);
        }

        if let Some(sm) = item.as_any().downcast_ref::<SetMemberActionItem>() {
            if handle_set_member(
                sm,
                parts,
                parts_pos,
                state,
                traits,
                traits_static,
                commands_start_pos,
                commands_end_pos,
                commands,
                class_name_path,
            )? == LoopOutcome::InterfaceDone
            {
                return Ok(LoopOutcome::InterfaceDone);
            }
        } else if let Some(iot) = item.as_any().downcast_ref::<ImplementsOpActionItem>() {
            state.implements_op = iot.superclasses.iter().map(|s| s.clone_box()).collect();
        } else if let Some(cm) = item.as_any().downcast_ref::<CallMethodActionItem>() {
            if handle_call_method(cm, state, traits)? == AddPropertyFlow::SkipItem {
                *parts_pos += 1;
                continue;
            }
        } else if let Some(cf) = item.as_any().downcast_ref::<CallFunctionActionItem>() {
            handle_call_function(cf, state, class_name_path)?;
        } else if item
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
            || item.as_any().downcast_ref::<ScriptEndItem>().is_some()
            || item
                .as_any()
                .downcast_ref::<TemporaryRegisterMark>()
                .is_some()
        {
            // Ignored values (Java empty branches).
        } else {
            return Err(AssertException::new(&format!(
                "unknown item - {}",
                simple_class_name(item.as_ref())
            )));
        }
        *parts_pos += 1;
    }
    Ok(LoopOutcome::Finished)
}

/// Fetches the loop item, unwrapping `PushItem` (Java
/// `item = pi.value`); a value-less push asserts
/// (Java would NPE in the unknown-item branch —
/// documented deviation).
fn fetch_loop_item(
    parts: &[Box<dyn GraphTargetItem>],
    index: usize,
) -> DetectorResult<Box<dyn GraphTargetItem>> {
    let raw = &parts[index];
    if let Some(pi) = raw.as_any().downcast_ref::<PushItem>() {
        return pi
            .value()
            .map(GraphTargetItem::clone_box)
            .ok_or_else(|| AssertException::new("unknown item - PushItem"));
    }
    Ok(raw.clone_box())
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    unused_assignments,
    reason = "mirrors the Java locals (reg state assigned in branches)"
)]
fn handle_set_member(
    sm: &SetMemberActionItem,
    parts: &[Box<dyn GraphTargetItem>],
    parts_pos: &mut usize,
    state: &mut ClassContentState,
    traits: &mut Vec<ClassTraitEntry>,
    traits_static: &mut Vec<bool>,
    commands_start_pos: usize,
    commands_end_pos: usize,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    class_name_path: &[String],
) -> DetectorResult<LoopOutcome> {
    let mut current_reg_id: i32 = -1;
    let mut reg_value: Option<Box<dyn GraphTargetItem>> = None;
    if let Some(temp_reg) = sm.object.as_any().downcast_ref::<TemporaryRegister>() {
        current_reg_id = temp_reg.get_reg_id();
        reg_value = Some(temp_reg.value().clone_box());
    } else if let Some(dv) = sm.object.as_any().downcast_ref::<DirectValueActionItem>()
        && let PushValue::Register(rn) = &dv.value
    {
        current_reg_id = rn.number;
        reg_value = dv.computed_reg_value.as_ref().map(|b| b.clone_box());
    } else {
        // Might be an interface declaration.
        let mut path = get_set_members_path(sm);
        if path.as_ref().is_none_or(Vec::is_empty) {
            return Err(AssertException::new("invalid setmember"));
        }
        if let Some(path) = path.as_mut()
            && path.first().is_some_and(|first| first == "_global")
        {
            path.remove(0);
        }
        if path.as_deref() != Some(class_name_path) {
            return Err(AssertException::new("wrong path in setmember"));
        }
        let converted = set_member_to_get_member(sm)
            .ok_or_else(|| AssertException::new("invalid setmember"))?;
        let interface_class = get_without_global(converted.as_ref());
        let value = sm.value().clone_box();
        let Some(func) = value.as_any().downcast_ref::<FunctionActionItem>() else {
            return Err(AssertException::new("not a function in setmember"));
        };
        if !func.function_name.is_empty() {
            return Err(AssertException::new("not unnamed func in setmember"));
        }
        if !func.actions.is_empty() {
            return Err(AssertException::new("not empty function in setmember"));
        }
        if !func.param_names.is_empty() {
            return Err(AssertException::new(
                "not empty params for function in setmember",
            ));
        }
        *parts_pos += 1;
        let mut implements_op: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        while *parts_pos < parts.len() {
            let next = &parts[*parts_pos];
            if let Some(io) = next.as_any().downcast_ref::<ImplementsOpActionItem>() {
                if !implements_op.is_empty() {
                    return Err(AssertException::new("multiple implementsAction"));
                }
                implements_op = io.superclasses.iter().map(|s| s.clone_box()).collect();
            } else {
                return Err(AssertException::new(&format!(
                    "unknown iface item: {}",
                    simple_class_name(next.as_ref())
                )));
            }
            *parts_pos += 1;
        }
        let ifs_item = InterfaceActionItem::new(interface_class, implements_op);
        replace_command_range(
            commands,
            commands_start_pos,
            commands_end_pos,
            Box::new(ifs_item),
        );
        remove_pop_after(commands, commands_start_pos);
        return Ok(LoopOutcome::InterfaceDone);
    }

    if current_reg_id != state.instance_reg && current_reg_id != state.class_reg {
        let Some(sm2) = reg_value
            .as_ref()
            .and_then(|v| v.as_any().downcast_ref::<SetMemberActionItem>())
            .cloned()
        else {
            return Err(AssertException::new(
                "temp register do not contain setmember",
            ));
        };
        let (path_source, is_prototype) =
            if get_as_string(sm2.object_name.as_ref(), "objectName")? == "prototype" {
                (sm2.object.clone_box(), true)
            } else {
                (
                    set_member_to_get_member(&sm2).ok_or_else(|| {
                        AssertException::new("temp register do not contain setmember")
                    })?,
                    false,
                )
            };
        let mut mem_path = get_members_path(path_source.as_ref());
        if mem_path.is_none() {
            return Err(AssertException::new("Invalid pathsource"));
        }
        if let Some(mem_path) = mem_path.as_mut()
            && !mem_path.is_empty()
            && mem_path.first().is_some_and(|first| first == "_global")
        {
            mem_path.remove(0);
        }
        if mem_path.as_deref() != Some(class_name_path) {
            return Err(AssertException::new(&format!(
                "Invalid path of setmember:{}",
                mem_path.unwrap_or_default().join(".")
            )));
        }
        let sr = sm2
            .value()
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .cloned()
            .ok_or_else(|| AssertException::new("Not storeregister"))?;
        if sr.register.number != current_reg_id {
            return Err(AssertException::new("Invalid storeregister"));
        }
        let sr_value = sr.value().clone_box();
        if is_prototype
            && (sr_value
                .as_any()
                .downcast_ref::<NewMethodActionItem>()
                .is_some()
                || sr_value
                    .as_any()
                    .downcast_ref::<NewObjectActionItem>()
                    .is_some())
        {
            state.extends_op = Some(new_to_get_member(sr_value.as_ref())?);
            state.instance_reg = current_reg_id;
        } else if !is_prototype
            && sr_value
                .as_any()
                .downcast_ref::<FunctionActionItem>()
                .is_some()
        {
            state.constructor = Some(sr_value);
            state.class_reg = current_reg_id;
        } else {
            return Err(AssertException::new(&format!(
                "invalid storeregister value: {}",
                simple_class_name(sr_value.as_ref())
            )));
        }
    }

    let mut trait_value = sm.value().clone_box();
    if let Some(func) = trait_value
        .as_any_mut()
        .downcast_mut::<FunctionActionItem>()
    {
        func.calculated_function_name = Some(sm.object_name.clone_box());
    }
    traits.push((sm.object_name.clone_box(), Some(trait_value)));
    if current_reg_id == state.instance_reg {
        traits_static.push(false);
    } else if current_reg_id == state.class_reg {
        traits_static.push(true);
    }
    Ok(LoopOutcome::Finished)
}

fn handle_call_function(
    cf: &CallFunctionActionItem,
    state: &ClassContentState,
    class_name_path: &[String],
) -> DetectorResult<()> {
    let fun_name = get_as_string(cf.function_name.as_ref(), "pushitem function name")?;
    if fun_name != "ASSetPropFlags" {
        return Err(AssertException::new(&format!(
            "unknown pushitem function call {fun_name}"
        )));
    }
    // ASSetPropFlags(a.b.c.D.prototype, null, 1) sets the
    // prototype hidden.
    if cf.arguments.len() != 3 {
        return Err(AssertException::new(&format!(
            "Invalid number of arguments to ASSetPropFlags:{}, 3 expected",
            cf.arguments.len()
        )));
    }
    let obj = cf.arguments[0].as_ref();
    let props = cf.arguments[1].as_ref();
    let flags = cf.arguments[2].as_ref();
    if let Some(dv) = obj.as_any().downcast_ref::<DirectValueActionItem>()
        && let PushValue::Register(rn) = &dv.value
    {
        if rn.number != state.instance_reg {
            return Err(AssertException::new("ASSetPropFlags not on instanceReg"));
        }
    } else {
        let mut path = get_members_path(obj);
        if let Some(path) = path.as_mut()
            && !path.is_empty()
            && path.first().is_some_and(|first| first == "_global")
        {
            path.remove(0);
        }
        let mut class_path_with_prototype: Vec<String> = class_name_path.to_vec();
        class_path_with_prototype.push("prototype".to_string());
        if path.as_deref() != Some(class_path_with_prototype.as_slice()) {
            return Err(AssertException::new("ASSetPropFlags not on prototype"));
        }
    }
    let props_is_null = props
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|dv| matches!(dv.value, PushValue::Null));
    if !props_is_null {
        return Err(AssertException::new(
            "ASSetPropFlags properties param not null",
        ));
    }
    let flags_is_one = flags
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|dv| matches!(dv.value, PushValue::Int(1)));
    if !flags_is_one {
        return Err(AssertException::new("ASSetPropFlags flags not set to 1"));
    }
    Ok(())
}
