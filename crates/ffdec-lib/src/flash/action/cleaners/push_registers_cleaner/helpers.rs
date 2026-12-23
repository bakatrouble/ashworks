// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers of
//! `ActionDefineFunctionPushRegistersCleaner`
//! (Java private helpers of the cleaner class).

use crate::flash::action::action::{Action, ActionBase};
use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::mutate::{action_key, add_action, index_of_key, references_for};
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::register::{ActionReturn, ActionStoreRegister};
use crate::graph::graph_source_item::GraphSourceItem;

/// Snapshot of the action before the finish part
/// (Java `actionBeforeFinishPart` reference; only
/// its classification is consulted later).
pub(super) enum BeforeFinish {
    /// Single `undefined` push (Java identity check;
    /// port enum unit variant is equivalent).
    PushUndefined,
    /// A return (already a return; nothing to add).
    Return,
    /// A jump (targets elsewhere; nothing to add).
    Jump,
    /// Anything else (may be another returned value).
    Other,
}

pub(super) fn snapshot_before_finish(action: &dyn Action) -> BeforeFinish {
    if let Some(push) = action.as_any().downcast_ref::<ActionPush>()
        && push.values.len() == 1
        && push.values[0] == PushValue::Undefined
    {
        return BeforeFinish::PushUndefined;
    }
    if action.as_any().downcast_ref::<ActionReturn>().is_some() {
        return BeforeFinish::Return;
    }
    if action.as_any().downcast_ref::<ActionJump>().is_some() {
        return BeforeFinish::Jump;
    }
    BeforeFinish::Other
}

/// Converts a Java-style signed index to `usize`
/// (negative/out-of-range clamps to 0; cleaner
/// indices are bounds-checked before use).
pub(super) fn usize_at(index: i32) -> usize {
    usize::try_from(index).unwrap_or(0)
}

/// Whether the optional action is of type `T`.
pub(super) fn is_action<T: 'static>(action: Option<&dyn Action>) -> bool {
    action.is_some_and(|action| action.as_any().downcast_ref::<T>().is_some())
}

/// Register number of a `StoreRegister` action.
pub(super) fn store_register_number(action: &dyn Action) -> Option<i32> {
    action
        .as_any()
        .downcast_ref::<ActionStoreRegister>()
        .map(|store| store.register_number)
}

/// Cloned push values of a `Push` action.
pub(super) fn push_values(action: &dyn Action) -> Option<std::rc::Rc<[PushValue]>> {
    action
        .as_any()
        .downcast_ref::<ActionPush>()
        .map(|push| push.values.clone())
}

/// A `Return` inheriting virtual address/file
/// offset from the replaced action (Java sets both
/// fields on the fresh `ActionReturn`).
pub(super) fn return_like(original: &dyn Action) -> ActionReturn {
    let mut replacement = ActionReturn::new();
    replacement.set_virtual_address(original.get_virtual_address());
    replacement.base.file_offset = original.get_file_offset();
    replacement
}

/// Builds a push action from values (Java
/// `new ActionPush(values, charset)`).
pub(super) fn push_with_values(values: Vec<PushValue>, charset: &str) -> ActionPush {
    let content_len: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    ActionPush {
        base: ActionBase::new(0x96, content_len, charset),
        values: std::rc::Rc::from(values),
        replacement: None,
        constant_pool: None,
    }
}
/// Register collection of `cleanPushRegisters`.
pub(super) fn push_registers_collect(code: &ActionList, pos: &mut i32) -> Option<Vec<i32>> {
    let mut pushed_registers: Vec<i32> = Vec::new();
    'loopregs: loop {
        let action = code.get(*pos)?;
        if action.as_any().downcast_ref::<ActionPush>().is_none() {
            break;
        }
        let Some(values) = push_values(action) else {
            break;
        };
        for value in values.iter() {
            if let PushValue::Register(register) = value {
                pushed_registers.push(register.number);
            } else {
                break 'loopregs;
            }
        }
        *pos += 1;
        if *pos >= i32::try_from(code.len()).unwrap_or(i32::MAX) {
            return None;
        }
    }
    Some(pushed_registers)
}

/// Return-reg/pop tail scan of `cleanPushRegisters`.
pub(super) fn scan_push_registers_return(
    code: &ActionList,
    start_index: i32,
    count: i32,
    pushed_registers: &[i32],
) -> Option<(i32, i32)> {
    let mut return_reg: i32 = -1;
    let mut pos = start_index + count - 1;
    if is_action::<ActionReturn>(code.get(pos)) {
        pos -= 1;
        if pos < start_index {
            return None;
        }
        let action = code.get(pos)?;
        let values = push_values(action)?;
        if values.len() != 1 {
            return None;
        }
        let PushValue::Register(register) = &values[0] else {
            return None;
        };
        return_reg = register.number;
        pos -= 1;
        if pos < start_index {
            return None;
        }
    }
    for expected in pushed_registers {
        if !is_action::<ActionPop>(code.get(pos)) {
            return None;
        }
        pos -= 1;
        if pos < start_index {
            return None;
        }
        let actual = code.get(pos).and_then(store_register_number)?;
        if actual != *expected {
            return None;
        }
        pos -= 1;
        if pos < start_index {
            return None;
        }
    }
    Some((return_reg, pos))
}

/// Finish-part scan bundle of `cleanPushRegisters`.
pub(super) struct PushFinishScan {
    pub(super) jumps_to_return_positions: Vec<i32>,
    pub(super) pos_before_finish_part: i32,
    pub(super) action_before_finish_part: Option<BeforeFinish>,
    pub(super) shared_return_target_key: Option<usize>,
}

/// Finish-part scan of `cleanPushRegisters`.
pub(super) fn push_registers_finish(
    code: &ActionList,
    start_index: i32,
    pos_in: i32,
    return_reg: i32,
) -> Option<PushFinishScan> {
    let mut jumps_to_return_positions: Vec<i32> = Vec::new();
    let mut pos_before_finish_part = pos_in;
    let mut action_before_finish_part: Option<BeforeFinish> = None;
    let mut shared_return_target_key: Option<usize> = None;
    let mut pos = pos_in;
    if return_reg > -1 {
        if !is_action::<ActionPop>(code.get(pos)) {
            return None;
        }
        pos -= 1;
        if pos < start_index {
            return None;
        }
        let asr_action = code.get(pos)?;
        let actual = store_register_number(asr_action)?;
        if actual != return_reg {
            return None;
        }
        let asr_key = action_key(asr_action);
        let mut action_with_refs_index = pos;
        // A zero jump may replace an unreachable
        // push of undefined; keep it as the shared
        // return when a conditional targets it (or
        // when the store has other references).
        if pos >= 1
            && let Some(prev_action) = code.get(pos - 1)
            && let Some(jump) = prev_action.as_any().downcast_ref::<ActionJump>()
            && jump.get_jump_offset() == 0
        {
            let ref_count = references_for(&code.actions, usize_at(pos)).len();
            let conditional_join =
                references_for(&code.actions, usize_at(pos - 1))
                    .iter()
                    .any(|&index| {
                        is_action::<ActionIf>(code.get(i32::try_from(index).unwrap_or(i32::MAX)))
                    });
            if ref_count == 1 && !conditional_join {
                action_with_refs_index = pos - 1;
                pos -= 1;
            }
        }
        for reference in references_for(&code.actions, usize_at(action_with_refs_index)) {
            let Some(referencing) = code.get(i32::try_from(reference).unwrap_or(i32::MAX)) else {
                continue;
            };
            if is_action::<ActionIf>(Some(referencing)) {
                shared_return_target_key = Some(asr_key);
                continue;
            }
            if !is_action::<ActionJump>(Some(referencing)) {
                return None;
            }
            jumps_to_return_positions.push(i32::try_from(reference).unwrap_or(i32::MAX));
        }
        pos -= 1;
        if !is_action::<ActionJump>(code.get(pos)) {
            action_before_finish_part = code.get(pos).map(snapshot_before_finish);
        }
        pos_before_finish_part = pos;
    }
    Some(PushFinishScan {
        jumps_to_return_positions,
        pos_before_finish_part,
        action_before_finish_part,
        shared_return_target_key,
    })
}

/// Jump/shared-return rewrite of `cleanPushRegisters`.
pub(super) fn push_registers_rewrite(
    code: &mut ActionList,
    mut jumps_to_return_positions: Vec<i32>,
    shared_return_target_key: Option<usize>,
    mut action_before_finish_part: Option<BeforeFinish>,
    return_reg: i32,
    mut pos_before_finish_part: i32,
    mut count: i32,
) -> (i32, i32) {
    jumps_to_return_positions.sort_unstable_by(|a, b| b.cmp(a));
    for index in jumps_to_return_positions {
        let Some(jump_action) = code.get(index) else {
            continue;
        };
        let replacement = return_like(jump_action);
        let charset = code.charset.clone();
        add_action(
            &mut code.actions,
            &charset,
            usize_at(index),
            Box::new(replacement),
            false,
            true,
        );
        code.remove_action(usize_at(index + 1));
    }

    if let Some(key) = shared_return_target_key
        && let index = index_of_key(&code.actions, key)
        && index >= 0
        && let Some(original) = code.get(index)
    {
        let replacement = return_like(original);
        let charset = code.charset.clone();
        add_action(
            &mut code.actions,
            &charset,
            usize_at(index),
            Box::new(replacement),
            false,
            true,
        );
        pos_before_finish_part = index;
        action_before_finish_part = None;
        count += 1;
    }

    if return_reg > -1
        && let Some(before) = action_before_finish_part
    {
        match before {
            BeforeFinish::PushUndefined => {
                code.remove_action(usize_at(pos_before_finish_part));
                pos_before_finish_part -= 1;
                count -= 1;
            }
            BeforeFinish::Return | BeforeFinish::Jump => {}
            BeforeFinish::Other => {
                pos_before_finish_part += 1;
                let mut replacement = ActionReturn::new();
                if let Some(action) = code.get(pos_before_finish_part) {
                    replacement
                        .base
                        .set_virtual_address(action.action_base().get_virtual_address());
                    replacement.base.file_offset = action.action_base().file_offset;
                }
                code.add_action(usize_at(pos_before_finish_part), Box::new(replacement));
                count += 1;
            }
        }
    }
    (pos_before_finish_part, count)
}
