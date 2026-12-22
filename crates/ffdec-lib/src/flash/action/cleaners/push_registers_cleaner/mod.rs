// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionDefineFunctionPushRegistersCleaner.java`:
//! unwraps the Flash-IDE register save/restore
//! prologue/epilogue injected around
//! `ActionDefineFunction` bodies (straight-line,
//! StackSwap-return, try/finally and jump-separated
//! shapes).
//!
//! Split map: this module holds the entry point,
//! the straight-line `cleanPushRegisters` core and
//! shared helpers; `restore_shapes` holds the
//! try/finally + StackSwap variants and
//! `matchesRestore`/`removeRegisterPushes`;
//! `jump_separated` holds the shuffled-prologue
//! variant and `followJumps`.
//!
//! Documented deviations: Java `IndexOutOfBounds`
//! paths return `false` (no cleaning) instead of
//! throwing; identity-keyed Java maps/lookups
//! (`HashMap<ActionPush, ...>`, `indexOf`) port as
//! boxed-action pointer keys (arena/list clones
//! elsewhere make object identity positional).

/// Shared helpers.
pub mod helpers;
/// Jump-separated (shuffled) prologue variant.
pub mod jump_follow;
pub mod jump_separated;
/// Try/finally and StackSwap restore shapes.
pub mod restore_shapes;

use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::list::{container_sizes, header_len};
use crate::flash::action::reader::mutate::action_key;
use crate::flash::action::reader::mutate::index_of_key;
use crate::flash::action::reader::mutate::{add_action, get_index_by_address, references_for};
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::helpers::swf_decompiler_plugin::SWFDecompilerListener;
use crate::flash::swf::container::Swf;
use helpers::{
    BeforeFinish, is_action, push_values, return_like, snapshot_before_finish,
    store_register_number, usize_at,
};

/// Cleaner for ActionDefineFunction push registers
/// (Java class doc: Flash IDE lower-format export
/// wraps bodies in register save/restore pushes
/// and jumps to a popping epilogue).
pub struct ActionDefineFunctionPushRegistersCleaner;

impl ActionDefineFunctionPushRegistersCleaner {
    /// Called when an action list is parsed (Java
    /// `actionListParsed`).
    pub fn action_list_parsed(&self, actions: &mut ActionList) {
        Self::clean_action_define_functions(actions);
    }

    /// Cleans every `ActionDefineFunction` body,
    /// innermost-last by reverse index order (Java
    /// `cleanActionDefineFunctions`).
    fn clean_action_define_functions(actions: &mut ActionList) {
        let mut i = i32::try_from(actions.len()).unwrap_or(i32::MAX) - 1;
        while i >= 0 {
            if let Some(end_address) = actions.get(i).and_then(|action| {
                action
                    .as_any()
                    .downcast_ref::<ActionDefineFunction>()
                    .map(|_| {
                        let sizes = container_sizes(action).unwrap_or_default();
                        action.get_address()
                            + header_len(action)
                            + sizes.first().copied().unwrap_or(0)
                    })
            }) {
                let last_index = get_index_by_address(&actions.actions, end_address);
                let start_index = i + 1;
                let count = last_index - start_index;
                if !Self::clean_push_registers(actions, start_index, count) {
                    Self::clean_jump_separated_registers(actions, start_index, last_index);
                }
            }
            i -= 1;
        }
    }

    /// Straight-line shape (Java
    /// `cleanPushRegisters`).
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    fn clean_push_registers(code: &mut ActionList, start_index: i32, count: i32) -> bool {
        // Java guards count == 0; negative counts
        // (end address unresolved) also decline here.
        if count <= 0 {
            return false;
        }
        let mut pushed_registers: Vec<i32> = Vec::new();
        let mut pos = start_index;
        'loopregs: loop {
            let Some(action) = code.get(pos) else {
                return false;
            };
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
            pos += 1;
            if pos >= i32::try_from(code.len()).unwrap_or(i32::MAX) {
                return false;
            }
        }
        if pushed_registers.is_empty() {
            return false;
        }
        if restore_shapes::clean_try_finally_registers(
            code,
            start_index,
            count,
            pos,
            &pushed_registers,
        ) {
            return true;
        }
        if restore_shapes::clean_stack_swap_returns(code, start_index, count, &pushed_registers) {
            return true;
        }

        let mut count = count;
        let mut return_reg: i32 = -1;
        pos = start_index + count - 1;
        if is_action::<ActionReturn>(code.get(pos)) {
            pos -= 1;
            if pos < start_index {
                return false;
            }
            let Some(action) = code.get(pos) else {
                return false;
            };
            let Some(values) = push_values(action) else {
                return false;
            };
            if values.len() != 1 {
                return false;
            }
            let PushValue::Register(register) = &values[0] else {
                return false;
            };
            return_reg = register.number;
            pos -= 1;
            if pos < start_index {
                return false;
            }
        }
        for expected in &pushed_registers {
            if !is_action::<ActionPop>(code.get(pos)) {
                return false;
            }
            pos -= 1;
            if pos < start_index {
                return false;
            }
            let Some(actual) = code.get(pos).and_then(store_register_number) else {
                return false;
            };
            if actual != *expected {
                return false;
            }
            pos -= 1;
            if pos < start_index {
                return false;
            }
        }

        let mut jumps_to_return_positions: Vec<i32> = Vec::new();
        let mut pos_before_finish_part: i32;
        let mut action_before_finish_part: Option<BeforeFinish> = None;
        let mut shared_return_target_key: Option<usize> = None;
        if return_reg > -1 {
            if !is_action::<ActionPop>(code.get(pos)) {
                return false;
            }
            pos -= 1;
            if pos < start_index {
                return false;
            }
            let Some(asr_action) = code.get(pos) else {
                return false;
            };
            let Some(actual) = store_register_number(asr_action) else {
                return false;
            };
            if actual != return_reg {
                return false;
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
                            is_action::<ActionIf>(
                                code.get(i32::try_from(index).unwrap_or(i32::MAX)),
                            )
                        });
                if ref_count == 1 && !conditional_join {
                    action_with_refs_index = pos - 1;
                    pos -= 1;
                }
            }
            for reference in references_for(&code.actions, usize_at(action_with_refs_index)) {
                let Some(referencing) = code.get(i32::try_from(reference).unwrap_or(i32::MAX))
                else {
                    continue;
                };
                if is_action::<ActionIf>(Some(referencing)) {
                    shared_return_target_key = Some(asr_key);
                    continue;
                }
                if !is_action::<ActionJump>(Some(referencing)) {
                    return false;
                }
                jumps_to_return_positions.push(i32::try_from(reference).unwrap_or(i32::MAX));
            }
            pos -= 1;
            if !is_action::<ActionJump>(code.get(pos)) {
                action_before_finish_part = code.get(pos).map(snapshot_before_finish);
            }
            pos_before_finish_part = pos;
        } else {
            pos_before_finish_part = pos;
        }

        // Replace jumps to the return epilogue with
        // returns (biggest index first, Java TreeSet).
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

        let remove_start_index = pos_before_finish_part + 1;
        let remove_count = start_index + count - remove_start_index;
        code.remove_action_count(
            usize::try_from(remove_start_index).unwrap_or(0),
            usize::try_from(remove_count).unwrap_or(0),
        );
        restore_shapes::remove_register_pushes(
            code,
            start_index,
            i32::try_from(pushed_registers.len()).unwrap_or(i32::MAX),
        );
        true
    }
}

impl SWFDecompilerListener for ActionDefineFunctionPushRegistersCleaner {
    fn action_list_parsed(&self, actions: &mut ActionList, _swf: Option<&Swf>) {
        ActionDefineFunctionPushRegistersCleaner::action_list_parsed(self, actions);
    }
}
