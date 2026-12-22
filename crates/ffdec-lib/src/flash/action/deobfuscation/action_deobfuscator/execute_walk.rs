// SPDX-License-Identifier: LGPL-3.0-or-later
//! Walk-state helpers of `execute_actions` (split
//! for the layout limit).

use std::collections::{HashMap, HashSet};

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

/// Shared state of [`execute_actions`].
pub(super) struct ExecuteWalk<'a1, 'a2, 'a4, 'a5, 'a6, S1, S2> {
    pub(super) fast: &'a1 FastActionList,
    pub(super) local_data: &'a2 mut LocalDataArea,
    pub(super) result: &'a4 mut ExecutionResult,
    pub(super) fake_functions: Option<&'a5 HashMap<String, ScriptValue, S1>>,
    pub(super) use_variables: bool,
    pub(super) starts_at_entry: bool,
    pub(super) loop_headers: &'a6 HashSet<usize, S2>,
    pub(super) instructions_processed: i32,
    pub(super) skipped_instructions: i32,
    pub(super) last_constant_pool: Option<Vec<String>>,
    pub(super) flags: u8,
    pub(super) entered_loops: HashSet<usize>,
}

impl<S1, S2> ExecuteWalk<'_, '_, '_, '_, '_, S1, S2> {
    fn skipped_unknown(&self) -> bool {
        self.flags & 1 != 0
    }

    fn set_skipped_unknown(&mut self) {
        self.flags |= 1;
    }

    pub(super) fn jumped_here(&self) -> bool {
        self.flags & 2 != 0
    }

    fn set_jumped_here(&mut self, value: bool) {
        if value {
            self.flags |= 2;
        } else {
            self.flags &= !2;
        }
    }

    fn jump_found(&self) -> bool {
        self.flags & 4 != 0
    }

    pub(super) fn set_jump_found(&mut self) {
        self.flags |= 4;
    }

    fn push_duplicate_before(&self) -> bool {
        self.flags & 8 != 0
    }

    pub(super) fn set_push_duplicate_before(&mut self, value: bool) {
        if value {
            self.flags |= 8;
        } else {
            self.flags &= !8;
        }
    }
}

/// Loop-entry phase of [`execute_actions`]; `true`
/// breaks the loop.
pub(super) fn execute_loop_entry<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &mut ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    item: usize,
) -> bool {
    if walk.fast.item(item).is_excluded() {
        return true;
    }
    if walk.instructions_processed > AS12_DEOBFUSCATOR_EXECUTION_LIMIT {
        return true;
    }
    if walk.loop_headers.contains(&item)
        && walk.local_data.stack.all_items_fixed()
        && walk.entered_loops.insert(item)
    {
        let mut entry = ExecutionResult {
            defines: walk.result.defines.clone(),
            ..Default::default()
        };
        capture_execution_result(
            item,
            walk.local_data,
            &mut entry,
            walk.instructions_processed,
            walk.skipped_instructions,
            if walk.skipped_unknown() {
                i32::MAX
            } else {
                walk.skipped_instructions
            },
            walk.last_constant_pool.as_deref(),
        );
        walk.result.loop_entries.push(entry);
    }
    false
}

/// Push-unresolved probe of [`execute_actions`].
pub(super) fn execute_push_unresolved<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    any: &dyn std::any::Any,
) -> bool {
    if let Some(push) = any.downcast_ref::<ActionPush>() {
        let mut unresolved = false;
        for value in push.values.iter() {
            match value {
                PushValue::Register(_) => unresolved = true,
                PushValue::Constant(index) => {
                    let out_of_range = match &walk.local_data.constant_pool {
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
pub(super) fn execute_whitelist<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &mut ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    item: usize,
    action: &dyn Action,
    any: &dyn std::any::Any,
    is_pop: bool,
) -> bool {
    if !walk.use_variables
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

    let whitelisted = is_whitelist_action(action) || (is_pop && walk.push_duplicate_before());
    if !whitelisted {
        if walk.starts_at_entry && walk.jump_found() && !is_pop && walk.instructions_processed > 0 {
            // At the script entry the entire stack
            // is known; keep a trailing fallback
            // capture (Java comment).
            if walk.result.item.is_some() {
                let trailing = ExecutionResult {
                    defines: walk.result.defines.clone(),
                    ..Default::default()
                };
                walk.result.trailing_result = Some(Box::new(trailing));
            }
            let capture_args = (
                walk.instructions_processed,
                walk.skipped_instructions,
                if walk.skipped_unknown() {
                    i32::MAX
                } else {
                    walk.skipped_instructions
                },
            );
            if let Some(trailing) = walk.result.trailing_result.as_deref_mut() {
                capture_execution_result(
                    item,
                    walk.local_data,
                    trailing,
                    capture_args.0,
                    capture_args.1,
                    capture_args.2,
                    walk.last_constant_pool.as_deref(),
                );
            } else {
                capture_execution_result(
                    item,
                    walk.local_data,
                    walk.result,
                    capture_args.0,
                    capture_args.1,
                    capture_args.2,
                    walk.last_constant_pool.as_deref(),
                );
            }
        }
        return true;
    }
    false
}

/// Pre-action phase of [`execute_actions`]; `true`
/// breaks the loop.
pub(super) fn execute_pre_actions<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &mut ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    action: &dyn Action,
    any: &dyn std::any::Any,
) -> bool {
    if let Some(pool_action) = any.downcast_ref::<ActionConstantPool>() {
        walk.last_constant_pool = Some(pool_action.constant_pool.clone());
    } else if any.downcast_ref::<ActionDefineLocal>().is_some() {
        if walk.local_data.stack.size() < 2 {
            return true;
        }
        let variable_name = match walk.local_data.stack.peek_at(2) {
            Some(value) => value_to_string(value),
            None => return true,
        };
        walk.result.defines.insert(variable_name);
    } else if any.downcast_ref::<ActionGetVariable>().is_some() {
        if walk.local_data.stack.is_empty() {
            return true;
        }
        let top = walk.local_data.peek();
        let variable_name = value_to_string(&top);
        if !walk.local_data.has_local_variable(&variable_name)
            && (!walk.starts_at_entry || !is_fake_name(&variable_name))
        {
            return true;
        }
    }

    if any.downcast_ref::<ActionCallFunction>().is_some() {
        if walk.local_data.stack.size() < 2 {
            return true;
        }
        let function_name = value_to_string(&walk.local_data.pop());
        let num_args = value_to_uint32(&walk.local_data.pop());
        if num_args == 0 {
            match walk
                .fake_functions
                .and_then(|fakes| fakes.get(&function_name))
            {
                Some(value) => {
                    let value = value.clone();
                    walk.local_data.push(value);
                }
                None => return true,
            }
        } else {
            return true;
        }
    } else if !action.action_execute(walk.local_data) {
        return true;
    }
    false
}

/// Advance phase of [`execute_actions`]; `true` breaks
/// the loop.
pub(super) fn execute_advance<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &mut ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    item: &mut usize,
    any: &dyn std::any::Any,
    is_end: bool,
) -> bool {
    if is_end {
        return false;
    }
    let prev_item = *item;
    let prev_jumped_here = walk.jumped_here();
    if walk.local_data.jump.take().is_some() {
        match walk.fast.item(prev_item).get_jump_target() {
            Some(next_item) => {
                *item = next_item;
                walk.set_jumped_here(true);
            }
            // Java would dereference null here
            // (caught by the reader catch-all);
            // the port stops instead.
            None => return true,
        }
    } else {
        if is_skip_next_action(any) {
            *item = walk.fast.item(*item).next;
        }
        *item = walk.fast.item(*item).next;
        walk.set_jumped_here(false);
    }
    walk.instructions_processed += 1;
    if !walk.skipped_unknown() {
        let mut is_jump_target = walk.fast.item(prev_item).is_jump_target()
            || walk
                .fast
                .item(walk.fast.item(prev_item).prev)
                .is_container_last_action();
        if is_jump_target && prev_jumped_here && walk.fast.item(prev_item).jumps_here_size() == 1 {
            is_jump_target = false;
        }
        if is_jump_target {
            walk.set_skipped_unknown();
        } else {
            walk.skipped_instructions += 1;
            if any.downcast_ref::<ActionIf>().is_some() {
                walk.set_skipped_unknown();
            }
        }
        if walk.jumped_here() {
            walk.set_skipped_unknown();
        }
    }
    false
}

/// Capture phase of [`execute_actions`]; `true` breaks
/// the loop.
pub(super) fn execute_capture<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    walk: &mut ExecuteWalk<'_, '_, '_, '_, '_, S1, S2>,
    item: usize,
    any: &dyn std::any::Any,
    is_end: bool,
    is_pop: bool,
) -> bool {
    let capture_now = is_end
        || (walk.local_data.stack.all_items_fixed()
            && (is_pop
                || any.downcast_ref::<ActionIf>().is_some()
                || (walk.jump_found() && any.downcast_ref::<ActionJump>().is_some())
                || any.downcast_ref::<ActionSetVariable>().is_some()));
    if capture_now {
        capture_execution_result(
            item,
            walk.local_data,
            walk.result,
            walk.instructions_processed,
            walk.skipped_instructions,
            if walk.skipped_unknown() {
                i32::MAX
            } else {
                walk.skipped_instructions
            },
            walk.last_constant_pool.as_deref(),
        );
        if is_end {
            return true;
        }
    }
    false
}
