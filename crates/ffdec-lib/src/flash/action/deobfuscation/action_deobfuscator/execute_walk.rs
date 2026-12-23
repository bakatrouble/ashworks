// SPDX-License-Identifier: LGPL-3.0-or-later
//! Execution-state helpers of `execute_actions`
//! (split for the layout limit): the executor's
//! owned state is one plain struct; each phase is
//! a free function taking only the borrowed
//! inputs it actually needs.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;

use crate::flash::action::action::Action;
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::script_value::{value_to_string, value_to_uint32};
use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::ActionSetVariable;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf5::{ActionCallFunction, ActionDefineLocal};

use super::results::{ExecutionResult, capture_execution_result};
use super::whitelist::is_whitelist_action;
use super::{AS12_DEOBFUSCATOR_EXECUTION_LIMIT, is_fake_name};

/// Phase-flag bits of [`ActionExecutionState`].
pub(super) const FLAG_SKIPPED_UNKNOWN: u8 = 1;
pub(super) const FLAG_JUMPED_HERE: u8 = 2;
pub(super) const FLAG_JUMP_FOUND: u8 = 4;
pub(super) const FLAG_PUSH_DUPLICATE_BEFORE: u8 = 8;

/// Owned state of [`execute_actions`]: progress
/// counters, captured constant pool, loop-entry
/// bookkeeping, phase flags (bit word), and the
/// two caller configuration switches.
pub(super) struct ActionExecutionState {
    pub(super) instructions_processed: i32,
    pub(super) skipped_instructions: i32,
    pub(super) last_constant_pool: Option<Vec<String>>,
    pub(super) entered_loops: HashSet<usize>,
    pub(super) flags: u8,
    pub(super) use_variables: bool,
    pub(super) starts_at_entry: bool,
}

impl ActionExecutionState {
    fn skipped_unknown(&self) -> bool {
        self.flags & FLAG_SKIPPED_UNKNOWN != 0
    }

    fn set_skipped_unknown(&mut self) {
        self.flags |= FLAG_SKIPPED_UNKNOWN;
    }

    pub(super) fn jumped_here(&self) -> bool {
        self.flags & FLAG_JUMPED_HERE != 0
    }

    fn set_jumped_here(&mut self, value: bool) {
        if value {
            self.flags |= FLAG_JUMPED_HERE;
        } else {
            self.flags &= !FLAG_JUMPED_HERE;
        }
    }

    fn jump_found(&self) -> bool {
        self.flags & FLAG_JUMP_FOUND != 0
    }

    pub(super) fn set_jump_found(&mut self) {
        self.flags |= FLAG_JUMP_FOUND;
    }

    fn push_duplicate_before(&self) -> bool {
        self.flags & FLAG_PUSH_DUPLICATE_BEFORE != 0
    }

    pub(super) fn set_push_duplicate_before(&mut self, value: bool) {
        if value {
            self.flags |= FLAG_PUSH_DUPLICATE_BEFORE;
        } else {
            self.flags &= !FLAG_PUSH_DUPLICATE_BEFORE;
        }
    }
}

fn skipped_bound(state: &ActionExecutionState) -> i32 {
    if state.skipped_unknown() {
        i32::MAX
    } else {
        state.skipped_instructions
    }
}

/// Loop-entry phase of [`execute_actions`]; `true`
/// breaks the loop.
pub(super) fn execute_loop_entry<S2: BuildHasher>(
    state: &mut ActionExecutionState,
    fast: &FastActionList,
    local_data: &mut LocalDataArea,
    result: &mut ExecutionResult,
    loop_headers: &HashSet<usize, S2>,
    item: usize,
) -> bool {
    if fast.item(item).is_excluded() {
        return true;
    }
    if state.instructions_processed > AS12_DEOBFUSCATOR_EXECUTION_LIMIT {
        return true;
    }
    if loop_headers.contains(&item)
        && local_data.stack.all_items_fixed()
        && state.entered_loops.insert(item)
    {
        let mut entry = ExecutionResult {
            defines: result.defines.clone(),
            ..Default::default()
        };
        capture_execution_result(
            item,
            local_data,
            &mut entry,
            state.instructions_processed,
            state.skipped_instructions,
            skipped_bound(state),
            state.last_constant_pool.as_deref(),
        );
        result.loop_entries.push(entry);
    }
    false
}

/// Push-unresolved probe of [`execute_actions`].
pub(super) fn execute_push_unresolved(local_data: &LocalDataArea, any: &dyn std::any::Any) -> bool {
    if let Some(push) = any.downcast_ref::<ActionPush>() {
        let mut unresolved = false;
        for value in push.values.iter() {
            match value {
                PushValue::Register(_) => unresolved = true,
                PushValue::Constant(index) => {
                    let out_of_range = match &local_data.constant_pool {
                        None => true,
                        Some(pool) => {
                            i64::from(index.index) >= i64::try_from(pool.len()).unwrap_or(i64::MAX)
                        }
                    };
                    if out_of_range {
                        unresolved = true;
                    }
                }
                _ => {}
            }
        }
        return unresolved;
    }
    false
}

/// Whitelist phase of [`execute_actions`]; `true`
/// breaks the loop.
pub(super) fn execute_whitelist(
    state: &mut ActionExecutionState,
    local_data: &mut LocalDataArea,
    result: &mut ExecutionResult,
    item: usize,
    action: &dyn Action,
    any: &dyn std::any::Any,
    is_pop: bool,
) -> bool {
    if !state.use_variables
        && (any.downcast_ref::<ActionDefineLocal>().is_some()
            || any.downcast_ref::<ActionGetVariable>().is_some()
            || any.downcast_ref::<ActionSetVariable>().is_some()
            || any.downcast_ref::<ActionConstantPool>().is_some()
            || any.downcast_ref::<ActionCallFunction>().is_some()
            || any.downcast_ref::<ActionReturn>().is_some()
            || any.downcast_ref::<ActionEnd>().is_some())
    {
        return true;
    }

    let whitelisted = is_whitelist_action(action) || (is_pop && state.push_duplicate_before());
    if !whitelisted {
        if state.starts_at_entry
            && state.jump_found()
            && !is_pop
            && state.instructions_processed > 0
        {
            // At the script entry the entire stack
            // is known; keep a trailing fallback
            // capture (Java comment).
            if result.item.is_some() {
                let trailing = ExecutionResult {
                    defines: result.defines.clone(),
                    ..Default::default()
                };
                result.trailing_result = Some(Box::new(trailing));
            }
            let bound = skipped_bound(state);
            if let Some(trailing) = result.trailing_result.as_deref_mut() {
                capture_execution_result(
                    item,
                    local_data,
                    trailing,
                    state.instructions_processed,
                    state.skipped_instructions,
                    bound,
                    state.last_constant_pool.as_deref(),
                );
            } else {
                capture_execution_result(
                    item,
                    local_data,
                    result,
                    state.instructions_processed,
                    state.skipped_instructions,
                    bound,
                    state.last_constant_pool.as_deref(),
                );
            }
        }
        return true;
    }
    false
}

/// Pre-action phase of [`execute_actions`]; `true`
/// breaks the loop.
pub(super) fn execute_pre_actions<S1: BuildHasher>(
    state: &mut ActionExecutionState,
    local_data: &mut LocalDataArea,
    result: &mut ExecutionResult,
    fake_functions: Option<&HashMap<String, ScriptValue, S1>>,
    action: &dyn Action,
    any: &dyn std::any::Any,
) -> bool {
    if let Some(pool_action) = any.downcast_ref::<ActionConstantPool>() {
        state.last_constant_pool = Some(pool_action.constant_pool.clone());
    } else if any.downcast_ref::<ActionDefineLocal>().is_some() {
        if local_data.stack.size() < 2 {
            return true;
        }
        let variable_name = match local_data.stack.peek_at(2) {
            Some(value) => value_to_string(value),
            None => return true,
        };
        result.defines.insert(variable_name);
    } else if any.downcast_ref::<ActionGetVariable>().is_some() {
        if local_data.stack.is_empty() {
            return true;
        }
        let top = local_data.peek();
        let variable_name = value_to_string(&top);
        if !local_data.has_local_variable(&variable_name)
            && (!state.starts_at_entry || !is_fake_name(&variable_name))
        {
            return true;
        }
    }

    if any.downcast_ref::<ActionCallFunction>().is_some() {
        if local_data.stack.size() < 2 {
            return true;
        }
        let function_name = value_to_string(&local_data.pop());
        let num_args = value_to_uint32(&local_data.pop());
        if num_args == 0 {
            match fake_functions.and_then(|fakes| fakes.get(&function_name)) {
                Some(value) => {
                    let value = value.clone();
                    local_data.push(value);
                }
                None => return true,
            }
        } else {
            return true;
        }
    } else if !action.action_execute(local_data) {
        return true;
    }
    false
}

/// Advance phase of [`execute_actions`]; `true` breaks
/// the loop.
pub(super) fn execute_advance(
    state: &mut ActionExecutionState,
    fast: &FastActionList,
    local_data: &mut LocalDataArea,
    item: &mut usize,
    any: &dyn std::any::Any,
    is_end: bool,
) -> bool {
    if is_end {
        return false;
    }
    let prev_item = *item;
    let prev_jumped_here = state.jumped_here();
    if local_data.jump.take().is_some() {
        match fast.item(prev_item).get_jump_target() {
            Some(next_item) => {
                *item = next_item;
                state.set_jumped_here(true);
            }
            // Java would dereference null here
            // (caught by the reader catch-all);
            // the port stops instead.
            None => return true,
        }
    } else {
        if is_skip_next_action(any) {
            *item = fast.item(*item).next;
        }
        *item = fast.item(*item).next;
        state.set_jumped_here(false);
    }
    state.instructions_processed += 1;
    if !state.skipped_unknown() {
        let mut is_jump_target = fast.item(prev_item).is_jump_target()
            || fast
                .item(fast.item(prev_item).prev)
                .is_container_last_action();
        if is_jump_target && prev_jumped_here && fast.item(prev_item).jumps_here_size() == 1 {
            is_jump_target = false;
        }
        if is_jump_target {
            state.set_skipped_unknown();
        } else {
            state.skipped_instructions += 1;
            if any.downcast_ref::<ActionIf>().is_some() {
                state.set_skipped_unknown();
            }
        }
        if state.jumped_here() {
            state.set_skipped_unknown();
        }
    }
    false
}

/// Capture phase of [`execute_actions`]; `true` breaks
/// the loop.
pub(super) fn execute_capture(
    state: &mut ActionExecutionState,
    local_data: &mut LocalDataArea,
    result: &mut ExecutionResult,
    item: usize,
    any: &dyn std::any::Any,
    is_end: bool,
    is_pop: bool,
) -> bool {
    let capture_now = is_end
        || (local_data.stack.all_items_fixed()
            && (is_pop
                || any.downcast_ref::<ActionIf>().is_some()
                || (state.jump_found() && any.downcast_ref::<ActionJump>().is_some())
                || any.downcast_ref::<ActionSetVariable>().is_some()));
    if capture_now {
        capture_execution_result(
            item,
            local_data,
            result,
            state.instructions_processed,
            state.skipped_instructions,
            skipped_bound(state),
            state.last_constant_pool.as_deref(),
        );
        if is_end {
            return true;
        }
    }
    false
}
