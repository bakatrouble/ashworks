// SPDX-License-Identifier: LGPL-3.0-or-later
//! Optimization passes (Java
//! `ActionDeobfuscator` private passes):
//! try-header removal, GetTime folding, the
//! entry/flow-order/ifs constant folding drivers
//! over `executeActions`, unproductive-start
//! analysis, and unused fake-variable removal.
//!
//! Documented deviations: `CancellableWorker`
//! checks dropped; Java iterator `null` peeks on
//! degenerate lists break the pass instead of
//! throwing (reader catch-all equivalent).

use crate::flash::action::deobfuscation::action_deobfuscator::execute::{
    ExecuteActionsInputs, ExecuteActionsOutputs,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::reader::list::{container_sizes, header_len};
use crate::flash::action::swf4::ActionGetTime;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf5::ActionIncrement;
use crate::flash::action::swf7::try_action::ActionTry;

use super::analysis;
use super::execute::execute_actions;
use super::pools::{get_constant_pool, get_known_constant_pools};
use super::replace::{get_loop_headers, replace_execution_result};
use super::results::ExecutionResult;
use super::{is_container_action, is_store_action};
use crate::flash::action::stage::Stage;

fn stage_cell() -> Rc<RefCell<Stage>> {
    Rc::new(RefCell::new(Stage::new(None)))
}

/// Removes try headers whose body is immediately
/// jumped out of (Java
/// `removeImmediatelyExitedTryHeaders`); the
/// iterator `remove()` targets the header item
/// itself (cursor.prev), ported as a direct
/// arena removal.
pub fn remove_immediately_exited_try_headers(fast: &mut FastActionList) {
    for try_item in fast.live_indices() {
        let Some(try_action) = fast
            .item(try_item)
            .action
            .as_any()
            .downcast_ref::<ActionTry>()
        else {
            continue;
        };
        if try_action.finally_block_flag {
            continue;
        }
        let Some(sizes) = container_sizes(fast.item(try_item).action.as_ref()) else {
            continue;
        };
        let Some(&try_size) = sizes.first() else {
            continue;
        };
        let start = fast.item(try_item).action.get_address()
            + header_len(fast.item(try_item).action.as_ref());
        let end = start + try_size;
        let mut first = fast.item(try_item).next;
        let mut visited: HashSet<usize> = HashSet::new();
        while fast
            .item(first)
            .action
            .as_any()
            .downcast_ref::<ActionJump>()
            .is_some()
            && fast.item(first).get_jump_target().is_some()
            && visited.insert(first)
        {
            let Some(target) = fast.item(first).get_jump_target() else {
                break;
            };
            first = target;
            let target_address = fast.item(first).action.get_address();
            if target_address >= start && target_address < end {
                continue;
            }
            // The initial jump cannot throw and leaves
            // the protected range immediately; its catch
            // handler can never run (Java comment).
            fast.remove_item(try_item);
            break;
        }
    }
}

/// Folds `GetTime, If` (and the `Increment`
/// variant) into unconditional jumps (Java
/// `removeGetTimes`).
pub fn remove_get_times(fast: &mut FastActionList) -> bool {
    if fast.is_empty() {
        return false;
    }
    let charset = fast.get_charset().to_string();
    let mut ret = false;
    let mut changed = true;
    let mut get_time_count = 1;
    while changed && get_time_count > 0 {
        changed = false;
        fast.remove_unreachable_actions();
        fast.remove_zero_jumps();
        get_time_count = 0;
        {
            let mut iterator = fast.iterator();
            while iterator.has_next() {
                let head_item = iterator.next_item();
                let Some(following_item) = iterator.peek(0) else {
                    break;
                };
                let head_any = iterator.action_of(head_item).as_any();
                let following_any = iterator.action_of(following_item).as_any();
                let is_get_time = head_any.downcast_ref::<ActionGetTime>().is_some();
                if is_get_time {
                    get_time_count += 1;
                }
                if is_get_time && following_any.downcast_ref::<ActionIf>().is_some() {
                    let target = iterator.jump_target_of(following_item);
                    iterator.next_item();
                    let inserted = iterator.add_action(Box::new(ActionJump::new(0, &charset)));
                    iterator.set_jump_target_of(inserted, target);
                    iterator.prev();
                    iterator.prev();
                    iterator.remove();
                    iterator.next_item();
                    iterator.remove();
                    iterator.next_item();
                    changed = true;
                    ret = true;
                    get_time_count -= 1;
                }
            }
        }
        if !changed && get_time_count > 0 {
            let mut iterator = fast.iterator();
            while iterator.has_next() {
                let head_item = iterator.next_item();
                let (Some(next_item), Some(following_item)) = (iterator.peek(0), iterator.peek(1))
                else {
                    break;
                };
                let head_any = iterator.action_of(head_item).as_any();
                let next_any = iterator.action_of(next_item).as_any();
                let following_any = iterator.action_of(following_item).as_any();
                if head_any.downcast_ref::<ActionGetTime>().is_some()
                    && next_any.downcast_ref::<ActionIncrement>().is_some()
                    && following_any.downcast_ref::<ActionIf>().is_some()
                {
                    let target = iterator.jump_target_of(following_item);
                    iterator.next_item();
                    iterator.next_item();
                    let inserted = iterator.add_action(Box::new(ActionJump::new(0, &charset)));
                    iterator.set_jump_target_of(inserted, target);
                    iterator.prev();
                    iterator.prev();
                    iterator.prev();
                    iterator.remove();
                    iterator.next_item();
                    iterator.remove();
                    iterator.next_item();
                    iterator.remove();
                    iterator.next_item();
                    changed = true;
                    ret = true;
                }
            }
        }
    }
    ret
}

/// Follow the script entry with known variable
/// assignments before examining every block
/// (Java `removeObfuscationAtEntry`).
pub fn remove_obfuscation_at_entry<S: std::hash::BuildHasher>(
    fast: &mut FastActionList,
    fake_functions: &HashMap<String, ScriptValue, S>,
) {
    if fast.is_empty() {
        return;
    }
    let charset = fast.get_charset().to_string();
    let mut local_data = LocalDataArea::new_with_preserve_order(stage_cell(), true);
    local_data.check_stack_size = false;
    let mut result = ExecutionResult::default();
    let Some(entry) = fast.first() else {
        return;
    };
    let pool = get_constant_pool(fast);
    let loop_headers = get_loop_headers(fast);
    execute_actions(
        &ExecuteActionsInputs {
            fast,
            start_item: entry,
            constant_pool: pool.as_ref(),
            fake_functions: Some(fake_functions),
            use_variables: true,
            starts_at_entry: true,
            loop_headers: &loop_headers,
        },
        &mut ExecuteActionsOutputs {
            local_data: &mut local_data,
            result: &mut result,
        },
    );
    if result.item.is_some() && result.result_value.is_none() {
        let _ = replace_execution_result(fast, entry, &result, false, &charset);
    }
}

/// Prefer reachable paths from the entry over
/// physical order (Java
/// `removeObfuscationInFlowOrder`).
pub fn remove_obfuscation_in_flow_order<S: std::hash::BuildHasher>(
    fast: &mut FastActionList,
    fake_functions: &HashMap<String, ScriptValue, S>,
) {
    let charset = fast.get_charset().to_string();
    fast.remove_unreachable_actions();
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: Vec<usize> = Vec::new();
    if let Some(first) = fast.first() {
        pending.push(first);
    }
    let mut pools = get_known_constant_pools(fast);
    let mut loop_headers = get_loop_headers(fast);
    let mut local_data = LocalDataArea::new_with_preserve_order(stage_cell(), true);
    let mut result = ExecutionResult::default();
    while let Some(item) = pending.pop() {
        if !visited.insert(item) {
            continue;
        }
        local_data.clear();
        // Real operations may change variables or
        // consume stack values (Java comment).
        local_data.check_stack_size = true;
        result.clear();
        let pool = pools.get(&item).cloned().unwrap_or_default();
        let stopped_at = execute_actions(
            &ExecuteActionsInputs {
                fast,
                start_item: item,
                constant_pool: pool.as_ref(),
                fake_functions: Some(fake_functions),
                use_variables: false,
                starts_at_entry: false,
                loop_headers: &loop_headers,
            },
            &mut ExecuteActionsOutputs {
                local_data: &mut local_data,
                result: &mut result,
            },
        );
        if result.item.is_some()
            && result.result_value.is_none()
            && replace_execution_result(fast, item, &result, true, &charset).is_some()
        {
            visited.clear();
            pending.clear();
            if let Some(first) = fast.first() {
                pending.push(first);
            }
            pools = get_known_constant_pools(fast);
            loop_headers = get_loop_headers(fast);
            continue;
        }
        if stopped_at != item {
            // Do not simulate every suffix of a long
            // literal prefix again (Java comment).
            pending.push(stopped_at);
            continue;
        }
        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if action.action_is_exit() || is_container_action(action) || is_store_action(action) {
            continue;
        }
        if any.downcast_ref::<ActionJump>().is_some() || any.downcast_ref::<ActionIf>().is_some() {
            if let Some(target) = fast.item(item).get_jump_target() {
                pending.push(target);
            }
            // A real condition is unknown here: visit
            // both successors (Java comment).
            if any.downcast_ref::<ActionIf>().is_some() {
                pending.push(fast.item(item).next);
            }
        } else if !action.action_is_branch() && !action.action_is_jump() {
            pending.push(fast.item(item).next);
        }
    }
}

/// Folds constant prefixes at each remaining
/// start (Java `removeObfuscationIfs`).
pub fn remove_obfuscation_ifs<S: std::hash::BuildHasher>(
    fast: &mut FastActionList,
    fake_functions: &HashMap<String, ScriptValue, S>,
    use_variables: bool,
) -> bool {
    if fast.is_empty() {
        return false;
    }
    let charset = fast.get_charset().to_string();
    let mut ret = false;
    fast.remove_unreachable_actions();
    fast.remove_zero_jumps();
    let pools = get_known_constant_pools(fast);
    let loop_headers = get_loop_headers(fast);
    let mut unproductive_pushes = analysis::get_unproductive_push_starts(fast, &pools);
    let mut local_data = LocalDataArea::new_with_preserve_order(stage_cell(), true);
    let mut result = ExecutionResult::default();
    let mut first = true;
    let mut pos = 0usize;
    loop {
        let live = fast.live_indices();
        if pos >= live.len() {
            break;
        }
        let action_item = live[pos];
        if !first && unproductive_pushes.contains(&action_item) {
            pos += 1;
            continue;
        }
        result.clear();
        local_data.clear();
        // When running from the first action, pops
        // from an empty stack yield undefineds (Java
        // comment with the obfuscated Not/If shape).
        local_data.check_stack_size = !first;
        let pool = pools.get(&action_item).cloned().unwrap_or_default();
        execute_actions(
            &ExecuteActionsInputs {
                fast,
                start_item: action_item,
                constant_pool: pool.as_ref(),
                fake_functions: Some(fake_functions),
                use_variables,
                starts_at_entry: first,
                loop_headers: &loop_headers,
            },
            &mut ExecuteActionsOutputs {
                local_data: &mut local_data,
                result: &mut result,
            },
        );
        if result.item.is_some()
            && result.result_value.is_none()
            && let Some(cursor) =
                replace_execution_result(fast, action_item, &result, true, &charset)
        {
            ret = true;
            if !unproductive_pushes.is_empty() {
                unproductive_pushes = analysis::get_unproductive_push_starts(fast, &pools);
            }
            let new_live = fast.live_indices();
            pos = new_live
                .iter()
                .position(|&index| index == cursor)
                .unwrap_or(new_live.len());
            first = false;
            continue;
        }
        first = false;
        pos += 1;
    }
    ret
}
