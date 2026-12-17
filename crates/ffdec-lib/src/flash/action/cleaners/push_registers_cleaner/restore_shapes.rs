// SPDX-License-Identifier: LGPL-3.0-or-later
//! Restore-shape variants of
//! `ActionDefineFunctionPushRegistersCleaner`:
//! try/finally cleanup and StackSwap returns,
//! plus the shared `matchesRestore` /
//! `removeRegisterPushes` helpers (Java private
//! methods of the cleaner class).

use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::list::{container_sizes, header_len};
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::action::swf5::ActionStackSwap;
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;

use super::helpers::{is_action, push_with_values, store_register_number, usize_at};

/// Whether the restore sequence for `registers`
/// (reverse order) matches at `pos` (Java
/// `matchesRestore`); `returning` additionally
/// expects a `StackSwap` before each store.
pub(super) fn matches_restore(
    code: &ActionList,
    pos: i32,
    start_index: i32,
    registers: &[i32],
    returning: bool,
) -> bool {
    if pos <= start_index {
        return false;
    }
    let mut pos = pos;
    for i in (0..registers.len()).rev() {
        if returning {
            if !is_action::<ActionStackSwap>(code.get(pos)) {
                return false;
            }
            pos += 1;
        }
        let Some(action) = code.get(pos) else {
            return false;
        };
        if store_register_number(action) != Some(registers[i]) {
            return false;
        }
        pos += 1;
        if !is_action::<ActionPop>(code.get(pos)) {
            return false;
        }
        pos += 1;
    }
    true
}

/// Removes the leading register pushes (Java
/// `removeRegisterPushes`).
pub(super) fn remove_register_pushes(code: &mut ActionList, start_index: i32, register_count: i32) {
    let mut pos = start_index;
    let mut registers_left = register_count;
    while let Some(action) = code.get(pos) {
        let Some(push) = action
            .as_any()
            .downcast_ref::<crate::flash::action::swf4::push::ActionPush>()
        else {
            break;
        };
        let values = push.values.clone();
        let constant_pool = push.constant_pool.clone();
        let mut new_values: Vec<PushValue> = Vec::new();
        for value in &values {
            if registers_left > 0
                && let PushValue::Register(_) = value
            {
                registers_left -= 1;
                continue;
            }
            new_values.push(value.clone());
        }
        if new_values.len() != values.len() {
            code.remove_action(usize_at(pos));
            if new_values.is_empty() {
                pos -= 1;
            } else {
                let charset = code.charset.clone();
                let mut replacement = push_with_values(new_values, &charset);
                replacement.constant_pool = constant_pool;
                code.add_action(usize_at(pos), Box::new(replacement));
            }
        }
        if registers_left == 0 {
            break;
        }
        pos += 1;
    }
}

/// StackSwap-return shape (Java
/// `cleanStackSwapReturns`): returns keep their
/// value on the stack via `StackSwap` before each
/// register restore.
#[allow(clippy::cognitive_complexity, reason = "Java method ported as written")]
pub(super) fn clean_stack_swap_returns(
    code: &mut ActionList,
    start_index: i32,
    count: i32,
    registers: &[i32],
) -> bool {
    let register_count = i32::try_from(registers.len()).unwrap_or(i32::MAX);
    let mut cleanup_ranges: Vec<(i32, i32)> = Vec::new();
    let mut nested_function_end: i64 = -1;
    let end_index = start_index + count;
    let mut i = start_index;
    while i < end_index {
        let Some(action) = code.get(i) else {
            return false;
        };
        if action.get_address() < nested_function_end {
            i += 1;
            continue;
        }
        let is_function = action
            .as_any()
            .downcast_ref::<ActionDefineFunction>()
            .is_some()
            || action
                .as_any()
                .downcast_ref::<ActionDefineFunction2>()
                .is_some();
        if is_function {
            let sizes = container_sizes(action).unwrap_or_default();
            nested_function_end =
                action.get_address() + header_len(action) + sizes.first().copied().unwrap_or(0);
            i += 1;
            continue;
        }
        if is_action::<ActionReturn>(Some(action)) {
            let cleanup_start = i - register_count * 3;
            if !matches_restore(code, cleanup_start, start_index, registers, true) {
                return false;
            }
            cleanup_ranges.push((cleanup_start, register_count * 3));
        }
        i += 1;
    }
    if cleanup_ranges.is_empty() {
        return false;
    }
    if !is_action::<ActionReturn>(code.get(end_index - 1)) {
        let cleanup_start = end_index - register_count * 2;
        if !matches_restore(code, cleanup_start, start_index, registers, false) {
            return false;
        }
        cleanup_ranges.push((cleanup_start, register_count * 2));
    }
    for (range_start, range_len) in cleanup_ranges.iter().rev() {
        code.remove_action_count(
            usize::try_from(*range_start).unwrap_or(0),
            usize::try_from(*range_len).unwrap_or(0),
        );
    }
    remove_register_pushes(code, start_index, register_count);
    true
}

/// Try/finally shape (Java
/// `cleanTryFinallyRegisters`): the register
/// restore lives in the finally block; the whole
/// `Try` header and tail restore are removed.
pub(super) fn clean_try_finally_registers(
    code: &mut ActionList,
    start_index: i32,
    count: i32,
    pos: i32,
    registers: &[i32],
) -> bool {
    let Some(action) = code.get(pos) else {
        return false;
    };
    let Some(try_action) = action.as_any().downcast_ref::<ActionTry>() else {
        return false;
    };
    let catch_block_flag = try_action.catch_block_flag;
    let finally_block_flag = try_action.finally_block_flag;
    let try_size = try_action.try_size;
    let address = action.get_address();
    let header = header_len(action);
    let sizes = container_sizes(action).unwrap_or_default();

    let register_count = i32::try_from(registers.len()).unwrap_or(i32::MAX);
    let end_index = start_index + count;
    let cleanup_start = end_index - register_count * 2;
    let Some(last) = code.get(end_index - 1) else {
        return false;
    };
    let end = last.get_address() + i64::from(last.get_total_action_length());
    // Java: catchBlockFlag || !finallyBlockFlag ||
    // getContainerSizes().get(1) != registers*5 ||
    // addr + header + trySize + sizes[1] != end ||
    // !matchesRestore(...)
    if catch_block_flag || !finally_block_flag {
        return false;
    }
    let Some(finally_size) = sizes.get(1).copied() else {
        return false;
    };
    if finally_size != i64::from(register_count) * 5
        || address + header + try_size + finally_size != end
        || !matches_restore(code, cleanup_start, start_index, registers, false)
    {
        return false;
    }
    code.remove_action_count(usize_at(cleanup_start), usize_at(register_count * 2));
    code.remove_action(usize_at(pos));
    remove_register_pushes(code, start_index, register_count);
    true
}
