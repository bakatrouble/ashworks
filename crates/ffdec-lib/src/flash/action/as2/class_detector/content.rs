// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-content prologue and assembly of
//! `ActionScript2ClassDetector.checkClassContent` (Java
//! lines 464-982; the trait loop lives in `member_loop`).
//!
//! Documented deviations: the compiled-but-unused
//! `__register` pattern and the collected-but-unused
//! defined-registers set of the Java prologue are not
//! modeled; the mid-prologue `classNameTargetPath`
//! assignment is overwritten unconditionally downstream
//! upstream and only the final rebuild is kept.

use std::collections::HashMap;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::flash::action::model::clauses::class_action_item::{ClassActionItem, ClassTraitEntry};
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::extends_implements_items::ExtendsActionItem;
use crate::flash::action::model::function_action_item::FunctionActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::model::temporary_register_mark::TemporaryRegisterMark;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;

use super::member_loop::{LoopOutcome, run_traits_loop};
use super::path::{get_as_string, get_members_path, get_set_members_path, get_without_global};
use super::{AssertException, DetectorResult, null_undefined_returns_descendants};

/// Mutable class-detection state threaded through the
/// prologue and the trait loop.
pub(super) struct ClassContentState {
    /// Extends operand (Java `extendsOp`).
    pub extends_op: Option<Box<dyn GraphTargetItem>>,
    /// Implements operands (Java `implementsOp`).
    pub implements_op: Vec<Box<dyn GraphTargetItem>>,
    /// Instance register (Java `instanceReg`).
    pub instance_reg: i32,
    /// Class register (Java `classReg`).
    pub class_reg: i32,
    /// Constructor function item (Java `constructor`).
    pub constructor: Option<Box<dyn GraphTargetItem>>,
}

fn at(parts: &[Box<dyn GraphTargetItem>], index: usize) -> Option<Box<dyn GraphTargetItem>> {
    parts.get(index).map(|item| item.clone_box())
}

fn next_item(
    parts: &[Box<dyn GraphTargetItem>],
    parts_pos: &mut usize,
) -> Option<Box<dyn GraphTargetItem>> {
    *parts_pos += 1;
    at(parts, *parts_pos)
}

/// Removes the inclusive command range and inserts the
/// replacement at its start (Java remove loop + `add`).
pub(super) fn replace_command_range(
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    start: usize,
    end: usize,
    replacement: Box<dyn GraphTargetItem>,
) {
    let end = end.min(commands.len().saturating_sub(1));
    if start <= end {
        commands.drain(start..=end);
    }
    commands.insert(start.min(commands.len()), replacement);
}

/// Removes a `§§pop` directly after the replaced range
/// (Java tail of `checkClassContent`).
pub(super) fn remove_pop_after(commands: &mut Vec<Box<dyn GraphTargetItem>>, start: usize) {
    if start + 1 < commands.len()
        && commands[start + 1]
            .as_any()
            .downcast_ref::<PopItem>()
            .is_some()
    {
        commands.remove(start + 1);
    }
}

/// Detects one class in `parts` starting at `parts_pos`,
/// folding the consumed command range into a
/// `ClassActionItem` (Java `checkClassContent`; false on
/// any assertion).
#[allow(clippy::too_many_arguments, reason = "mirrors the Java signature")]
pub(super) fn check_class_content(
    uninitialized_class_traits: &UninitializedClassTraits,
    parts: &[Box<dyn GraphTargetItem>],
    variables: &HashMap<String, Box<dyn GraphTargetItem>>,
    parts_pos_in: usize,
    commands_start_pos: usize,
    commands_end_pos: usize,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    class_name_path: &[String],
    script_path: &str,
) -> bool {
    let _ = variables;
    let _ = script_path;
    check_class_content_inner(
        uninitialized_class_traits,
        parts,
        parts_pos_in,
        commands_start_pos,
        commands_end_pos,
        commands,
        class_name_path,
    )
    .unwrap_or_default()
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java checkClassContent kept sequential"
)]
fn check_class_content_inner(
    uninitialized_class_traits: &UninitializedClassTraits,
    parts: &[Box<dyn GraphTargetItem>],
    mut parts_pos: usize,
    commands_start_pos: usize,
    commands_end_pos: usize,
    commands: &mut Vec<Box<dyn GraphTargetItem>>,
    class_name_path: &[String],
) -> DetectorResult<bool> {
    let mut state = ClassContentState {
        extends_op: None,
        implements_op: Vec::new(),
        instance_reg: -1,
        class_reg: -1,
        constructor: None,
    };

    if parts.len() > parts_pos {
        let mut item = at(parts, parts_pos);
        if item
            .as_ref()
            .is_some_and(|i| i.as_any().downcast_ref::<TemporaryRegisterMark>().is_some())
            && parts_pos + 1 < parts.len()
        {
            parts_pos += 1;
            item = at(parts, parts_pos);
        }

        if let Some(sm) = item
            .as_ref()
            .and_then(|i| i.as_any().downcast_ref::<SetMemberActionItem>())
        {
            let mut mem_path = get_set_members_path(sm);
            if let Some(mem_path) = mem_path.as_mut()
                && mem_path.first().is_some_and(|first| first == "_global")
            {
                mem_path.remove(0);
            }
            if mem_path.as_deref() == Some(class_name_path)
                && let Some(store) = sm
                    .value()
                    .as_any()
                    .downcast_ref::<StoreRegisterActionItem>()
            {
                state.constructor = Some(store.value().clone_box());
                item = next_item(parts, &mut parts_pos);
            }
        }

        if let Some(et) = item
            .as_ref()
            .and_then(|i| i.as_any().downcast_ref::<ExtendsActionItem>())
        {
            state.extends_op = Some(get_without_global(et.superclass.as_ref()));
            item = next_item(parts, &mut parts_pos);
        }

        if let Some(sm) = item
            .as_ref()
            .and_then(|i| i.as_any().downcast_ref::<SetMemberActionItem>())
        {
            let mut proto_path: Vec<String> = class_name_path.to_vec();
            proto_path.push("prototype".to_string());
            let mut sm_path = get_set_members_path(sm);
            if let Some(sm_path) = sm_path.as_mut()
                && sm_path.first().is_some_and(|first| first == "_global")
            {
                sm_path.remove(0);
            }
            if sm_path.as_deref() == Some(proto_path.as_slice())
                && sm
                    .value()
                    .as_any()
                    .downcast_ref::<StoreRegisterActionItem>()
                    .is_some()
            {
                item = next_item(parts, &mut parts_pos);
            }
        }

        if let Some(sr) = item
            .as_ref()
            .and_then(|i| i.as_any().downcast_ref::<StoreRegisterActionItem>())
        {
            state.instance_reg = sr.register.number;
            let value = sr.value();
            let Some(gm) = value.as_any().downcast_ref::<GetMemberActionItem>() else {
                return Err(AssertException::new("Not Getmember in StoreRegister"));
            };
            let Some(treg) = gm.object.as_any().downcast_ref::<TemporaryRegister>() else {
                return Err(AssertException::new(
                    "Getmember does not have TemporaryRegister as object",
                ));
            };
            state.class_reg = treg.get_reg_id();
            if get_as_string(gm.member_name.as_ref(), "memberName")? != "prototype" {
                return Err(AssertException::new("memberName not \"prototype\""));
            }
            let treg_value = treg.value().clone_box();
            let set_item: Option<Box<dyn GraphTargetItem>> = if treg_value
                .as_any()
                .downcast_ref::<SetMemberActionItem>()
                .is_some()
                || treg_value
                    .as_any()
                    .downcast_ref::<SetVariableActionItem>()
                    .is_some()
            {
                Some(treg_value)
            } else {
                None
            };
            let Some(set_item) = set_item else {
                return Err(AssertException::new(
                    "temporaryreg value not setmember/setvariable",
                ));
            };
            let mut path = get_set_members_path(set_item.as_ref());
            if path.as_ref().is_none_or(Vec::is_empty) {
                return Err(AssertException::new(
                    "Cannot detect class - tempreg value is not a path",
                ));
            }
            if let Some(path) = path.as_mut()
                && path.first().is_some_and(|first| first == "_global")
            {
                path.remove(0);
            }
            if path.as_deref() != Some(class_name_path) {
                return Err(AssertException::new(
                    "temporaryreg value does not match class path",
                ));
            }
            let set_value: &dyn GraphTargetItem =
                if let Some(sm) = set_item.as_any().downcast_ref::<SetMemberActionItem>() {
                    sm.value()
                } else if let Some(sv) = set_item.as_any().downcast_ref::<SetVariableActionItem>() {
                    sv.value()
                } else {
                    return Err(AssertException::new(
                        "temporaryreg value not setmember/setvariable",
                    ));
                };
            let Some(store) = set_value.as_any().downcast_ref::<StoreRegisterActionItem>() else {
                return Err(AssertException::new(
                    "Constructor expected to be in storeregister",
                ));
            };
            let inner_value = store.value().clone_box();
            if inner_value
                .as_any()
                .downcast_ref::<FunctionActionItem>()
                .is_none()
            {
                return Err(AssertException::new("Constructor expected as functionitem"));
            }
            state.constructor = Some(inner_value);
            parts_pos += 1;
        }
    }

    // Java rebuilds the target path unconditionally here
    // (the in-loop assignment above is dead upstream).
    let mut class_name_target_path: Box<dyn GraphTargetItem> =
        Box::new(GetVariableActionItem::new(
            None,
            None,
            Box::new(DirectValueActionItem::new_value(PushValue::Str(
                class_name_path.first().cloned().unwrap_or_default(),
            ))),
        ));
    for segment in class_name_path.iter().skip(1) {
        class_name_target_path = Box::new(GetMemberActionItem::new(
            None,
            None,
            class_name_target_path,
            Box::new(DirectValueActionItem::new_value(PushValue::Str(
                segment.clone(),
            ))),
        ));
    }

    let mut traits: Vec<ClassTraitEntry> = Vec::new();
    let mut traits_static: Vec<bool> = Vec::new();
    match run_traits_loop(
        parts,
        &mut parts_pos,
        &mut state,
        &mut traits,
        &mut traits_static,
        commands_start_pos,
        commands_end_pos,
        commands,
        class_name_path,
    )? {
        LoopOutcome::InterfaceDone => return Ok(true),
        LoopOutcome::Finished => {}
    }

    if let Some(constructor) = state.constructor.take() {
        // Add constructor as trait (Java final block).
        traits_static.insert(0, false);
        let class_base_name = DirectValueActionItem::new_value(PushValue::Str(
            class_name_path.last().cloned().unwrap_or_default(),
        ));
        let mut constructor = constructor;
        if let Some(func) = constructor
            .as_any_mut()
            .downcast_mut::<FunctionActionItem>()
        {
            func.calculated_function_name = Some(Box::new(class_base_name.clone()));
            null_undefined_returns_descendants(&mut func.actions);
        }
        traits.insert(0, (Box::new(class_base_name), Some(constructor)));
    }

    let full_class_name =
        get_members_path(class_name_target_path.as_ref()).map_or_default(|path| path.join("."));
    if let Some(class_traits) = uninitialized_class_traits.get(&full_class_name) {
        for (t, trait_) in class_traits.values().enumerate() {
            traits_static.insert(t, trait_.is_static());
            traits.insert(
                t,
                (
                    Box::new(DirectValueActionItem::new_value(PushValue::Str(
                        trait_.get_name(),
                    ))),
                    None,
                ),
            );
        }
    }

    let cls_item = ClassActionItem::new(
        class_name_target_path,
        state.extends_op.take(),
        std::mem::take(&mut state.implements_op),
        traits,
        traits_static,
    );
    replace_command_range(
        commands,
        commands_start_pos,
        commands_end_pos,
        Box::new(cls_item),
    );
    remove_pop_after(commands, commands_start_pos);
    Ok(true)
}
