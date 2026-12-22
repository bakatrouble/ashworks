// SPDX-License-Identifier: LGPL-3.0-or-later
//! `executeActions` interpreter (Java
//! `ActionDeobfuscator.executeActions` +
//! `captureExecutionResult`): symbolically
//! executes a constant-action prefix over the
//! arena list, capturing stack/variable results
//! and skipped-instruction bounds for the
//! replacement passes.
//!
//! Documented deviations: `InterruptedException`
//! checks dropped (no interruption model); a
//! `null` jump target (Java `null` item) breaks
//! instead of throwing; negative constant
//! indexes fall back to the `constantN` form
//! instead of Java's out-of-bounds throw.
//! `ExecutionResult` lives in `results`.

use std::collections::{HashMap, HashSet};

use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::script_value::{value_to_string, value_to_uint32};
use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf4::{ActionPop, ActionSetVariable};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf5::{ActionCallFunction, ActionDefineLocal, ActionPushDuplicate};

use super::results::{ExecutionResult, capture_execution_result};
use super::whitelist::is_whitelist_action;
use super::{
    AS12_DEOBFUSCATOR_EXECUTION_LIMIT, can_skip_container_boundary_at_entry, is_fake_name,
};
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::ActionNot;

/// Arguments for [`execute_actions`].
pub(super) struct ExecuteActionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, S1, S2> {
    pub fast: &'a1 FastActionList,
    pub start_item: usize,
    pub local_data: &'a2 mut LocalDataArea,
    pub constant_pool: Option<&'a3 ActionConstantPool>,
    pub result: &'a4 mut ExecutionResult,
    pub fake_functions: Option<&'a5 HashMap<String, ScriptValue, S1>>,
    pub use_variables: bool,
    pub starts_at_entry: bool,
    pub loop_headers: &'a6 HashSet<usize, S2>,
}

/// Executes actions from `item` (Java
/// `executeActions`); returns the stop item
/// arena index.
///
/// `local_data.stack` must be a
/// `FixItemCounterStack` (port concrete type).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn execute_actions<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    args: ExecuteActionsArgs<'_, '_, '_, '_, '_, '_, S1, S2>,
) -> usize {
    let ExecuteActionsArgs {
        fast,
        start_item,
        local_data,
        constant_pool,
        result,
        fake_functions,
        use_variables,
        starts_at_entry,
        loop_headers,
    } = args;
    let mut item = start_item;
    if fast.item(item).action.action_is_exit() {
        return item;
    }
    local_data.constant_pool = constant_pool.map(|pool| pool.constant_pool.clone());
    let mut instructions_processed: i32 = 0;
    let mut skipped_instructions: i32 = 0;
    let mut last_constant_pool: Option<Vec<String>> = None;
    let mut skipped_unknown = false;
    let mut jumped_here = true;
    let mut jump_found = false;
    let mut push_duplicate_before = false;
    let mut entered_loops: HashSet<usize> = HashSet::new();

    loop {
        if fast.item(item).is_excluded() {
            break;
        }
        if instructions_processed > AS12_DEOBFUSCATOR_EXECUTION_LIMIT {
            break;
        }
        if loop_headers.contains(&item)
            && local_data.stack.all_items_fixed()
            && entered_loops.insert(item)
        {
            let mut entry = ExecutionResult {
                defines: result.defines.clone(),
                ..Default::default()
            };
            capture_execution_result(
                item,
                local_data,
                &mut entry,
                instructions_processed,
                skipped_instructions,
                if skipped_unknown {
                    i32::MAX
                } else {
                    skipped_instructions
                },
                last_constant_pool.as_deref(),
            );
            result.loop_entries.push(entry);
        }

        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if let Some(push) = any.downcast_ref::<ActionPush>() {
            let mut unresolved = false;
            for value in push.values.iter() {
                match value {
                    PushValue::Register(_) => unresolved = true,
                    PushValue::Constant(index) => {
                        let out_of_range = match &local_data.constant_pool {
                            None => true,
                            Some(pool) => {
                                i64::from(index.index)
                                    >= i64::try_from(pool.len()).unwrap_or(i64::MAX)
                            }
                        };
                        if out_of_range {
                            unresolved = true;
                        }
                    }
                    _ => {}
                }
            }
            if unresolved {
                return item;
            }
        }

        let is_pop = any.downcast_ref::<ActionPop>().is_some();
        if !use_variables
            && (any.downcast_ref::<ActionDefineLocal>().is_some()
                || any.downcast_ref::<ActionGetVariable>().is_some()
                || any.downcast_ref::<ActionSetVariable>().is_some()
                || any.downcast_ref::<ActionConstantPool>().is_some()
                || any.downcast_ref::<ActionCallFunction>().is_some()
                || any.downcast_ref::<ActionReturn>().is_some()
                || any.downcast_ref::<ActionEnd>().is_some())
        {
            break;
        }

        let whitelisted = is_whitelist_action(action) || (is_pop && push_duplicate_before);
        if !whitelisted {
            if starts_at_entry && jump_found && !is_pop && instructions_processed > 0 {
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
                let capture_args = (
                    instructions_processed,
                    skipped_instructions,
                    if skipped_unknown {
                        i32::MAX
                    } else {
                        skipped_instructions
                    },
                );
                if let Some(trailing) = result.trailing_result.as_deref_mut() {
                    capture_execution_result(
                        item,
                        local_data,
                        trailing,
                        capture_args.0,
                        capture_args.1,
                        capture_args.2,
                        last_constant_pool.as_deref(),
                    );
                } else {
                    capture_execution_result(
                        item,
                        local_data,
                        result,
                        capture_args.0,
                        capture_args.1,
                        capture_args.2,
                        last_constant_pool.as_deref(),
                    );
                }
            }
            break;
        }

        if let Some(pool_action) = any.downcast_ref::<ActionConstantPool>() {
            last_constant_pool = Some(pool_action.constant_pool.clone());
        } else if any.downcast_ref::<ActionDefineLocal>().is_some() {
            if local_data.stack.size() < 2 {
                break;
            }
            let variable_name = match local_data.stack.peek_at(2) {
                Some(value) => value_to_string(value),
                None => break,
            };
            result.defines.insert(variable_name);
        } else if any.downcast_ref::<ActionGetVariable>().is_some() {
            if local_data.stack.is_empty() {
                break;
            }
            let top = local_data.peek();
            let variable_name = value_to_string(&top);
            if !local_data.has_local_variable(&variable_name)
                && (!starts_at_entry || !is_fake_name(&variable_name))
            {
                break;
            }
        }

        if any.downcast_ref::<ActionCallFunction>().is_some() {
            if local_data.stack.size() < 2 {
                break;
            }
            let function_name = value_to_string(&local_data.pop());
            let num_args = value_to_uint32(&local_data.pop());
            if num_args == 0 {
                match fake_functions.and_then(|fakes| fakes.get(&function_name)) {
                    Some(value) => {
                        let value = value.clone();
                        local_data.push(value);
                    }
                    None => break,
                }
            } else {
                break;
            }
        } else if !action.action_execute(local_data) {
            break;
        }

        if let Some(push) = any.downcast_ref::<ActionPush>() {
            instructions_processed += i32::try_from(push.values.len()).unwrap_or(i32::MAX) - 1;
        }
        if any.downcast_ref::<ActionPushDuplicate>().is_some() {
            push_duplicate_before = true;
        } else if any.downcast_ref::<ActionIf>().is_none()
            && any.downcast_ref::<ActionJump>().is_none()
            && any.downcast_ref::<ActionNot>().is_none()
        {
            push_duplicate_before = false;
        }

        let is_end = any.downcast_ref::<ActionEnd>().is_some();
        if !is_end {
            let prev_item = item;
            let prev_jumped_here = jumped_here;
            if local_data.jump.take().is_some() {
                match fast.item(prev_item).get_jump_target() {
                    Some(next_item) => {
                        item = next_item;
                        jumped_here = true;
                    }
                    // Java would dereference null here
                    // (caught by the reader catch-all);
                    // the port stops instead.
                    None => break,
                }
            } else {
                if is_skip_next_action(any) {
                    item = fast.item(item).next;
                }
                item = fast.item(item).next;
                jumped_here = false;
            }
            instructions_processed += 1;
            if !skipped_unknown {
                let mut is_jump_target = fast.item(prev_item).is_jump_target()
                    || fast
                        .item(fast.item(prev_item).prev)
                        .is_container_last_action();
                if is_jump_target && prev_jumped_here && fast.item(prev_item).jumps_here_size() == 1
                {
                    is_jump_target = false;
                }
                if is_jump_target {
                    skipped_unknown = true;
                } else {
                    skipped_instructions += 1;
                    if any.downcast_ref::<ActionIf>().is_some() {
                        skipped_unknown = true;
                    }
                }
                if jumped_here {
                    skipped_unknown = true;
                }
            }
        }

        let capture_now = is_end
            || (local_data.stack.all_items_fixed()
                && (is_pop
                    || any.downcast_ref::<ActionIf>().is_some()
                    || (jump_found && any.downcast_ref::<ActionJump>().is_some())
                    || any.downcast_ref::<ActionSetVariable>().is_some()));
        if capture_now {
            capture_execution_result(
                item,
                local_data,
                result,
                instructions_processed,
                skipped_instructions,
                if skipped_unknown {
                    i32::MAX
                } else {
                    skipped_instructions
                },
                last_constant_pool.as_deref(),
            );
            if is_end {
                break;
            }
        }

        if jumped_here {
            let prev = fast.item(item).prev;
            let prev_item = fast.item(prev);
            if prev_item.is_container_last_action() {
                let containers: Vec<usize> = prev_item.last_action_of.clone();
                let blocked = !starts_at_entry
                    || containers.iter().any(|container| {
                        !can_skip_container_boundary_at_entry(fast.item(*container).action.as_ref())
                    });
                if blocked {
                    break;
                }
            }
        }

        if any.downcast_ref::<ActionReturn>().is_some() {
            result.result_value.clone_from(&local_data.return_value);
            break;
        }
        if any.downcast_ref::<ActionJump>().is_some() {
            jump_found = true;
        }
    }
    item
}
