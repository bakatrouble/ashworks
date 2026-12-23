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
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::ActionPushDuplicate;
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;

use super::can_skip_container_boundary_at_entry;
use super::execute_walk::{
    ActionExecutionState, FLAG_JUMPED_HERE, execute_advance, execute_capture, execute_loop_entry,
    execute_pre_actions, execute_push_unresolved, execute_whitelist,
};
use super::results::ExecutionResult;
use crate::flash::action::swf4::ActionNot;

/// Read-only inputs of [`execute_actions`].
pub(super) struct ExecuteActionsInputs<'a, S1, S2> {
    pub fast: &'a FastActionList,
    pub start_item: usize,
    pub constant_pool: Option<&'a ActionConstantPool>,
    pub fake_functions: Option<&'a HashMap<String, ScriptValue, S1>>,
    pub use_variables: bool,
    pub starts_at_entry: bool,
    pub loop_headers: &'a HashSet<usize, S2>,
}

/// Mutable outputs of [`execute_actions`].
pub(super) struct ExecuteActionsOutputs<'a> {
    pub local_data: &'a mut LocalDataArea,
    pub result: &'a mut ExecutionResult,
}

/// Executes actions from `item` (Java
/// `executeActions`); returns the stop item
/// arena index.
///
/// `local_data.stack` must be a
/// `FixItemCounterStack` (port concrete type).
pub(super) fn execute_actions<S1: std::hash::BuildHasher, S2: std::hash::BuildHasher>(
    inputs: &ExecuteActionsInputs<'_, S1, S2>,
    outputs: &mut ExecuteActionsOutputs<'_>,
) -> usize {
    let fast = inputs.fast;
    let start_item = inputs.start_item;
    let constant_pool = inputs.constant_pool;
    let fake_functions = inputs.fake_functions;
    let use_variables = inputs.use_variables;
    let starts_at_entry = inputs.starts_at_entry;
    let loop_headers = inputs.loop_headers;
    let local_data = &mut *outputs.local_data;
    let result = &mut *outputs.result;

    let mut item = start_item;
    if fast.item(item).action.action_is_exit() {
        return item;
    }
    local_data.constant_pool = constant_pool.map(|pool| pool.constant_pool.clone());
    let mut state = ActionExecutionState {
        instructions_processed: 0,
        skipped_instructions: 0,
        last_constant_pool: None,
        entered_loops: HashSet::new(),
        flags: FLAG_JUMPED_HERE,
        use_variables,
        starts_at_entry,
    };

    loop {
        if execute_loop_entry(&mut state, fast, local_data, result, loop_headers, item) {
            break;
        }

        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if execute_push_unresolved(local_data, any) {
            return item;
        }

        let is_pop = any.downcast_ref::<ActionPop>().is_some();
        if execute_whitelist(&mut state, local_data, result, item, action, any, is_pop) {
            break;
        }

        if execute_pre_actions(&mut state, local_data, result, fake_functions, action, any) {
            break;
        }

        if let Some(push) = any.downcast_ref::<ActionPush>() {
            state.instructions_processed +=
                i32::try_from(push.values.len()).unwrap_or(i32::MAX) - 1;
        }
        if any.downcast_ref::<ActionPushDuplicate>().is_some() {
            state.set_push_duplicate_before(true);
        } else if any.downcast_ref::<ActionIf>().is_none()
            && any.downcast_ref::<ActionJump>().is_none()
            && any.downcast_ref::<ActionNot>().is_none()
        {
            state.set_push_duplicate_before(false);
        }

        let is_end = any.downcast_ref::<ActionEnd>().is_some();
        if execute_advance(&mut state, fast, local_data, &mut item, any, is_end) {
            break;
        }

        if execute_capture(&mut state, local_data, result, item, any, is_end, is_pop) {
            break;
        }

        if state.jumped_here() {
            let prev = fast.item(item).prev;
            let prev_item = fast.item(prev);
            if prev_item.is_container_last_action() {
                let containers: Vec<usize> = prev_item.last_action_of.clone();
                let blocked = !state.starts_at_entry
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
            state.set_jump_found();
        }
    }
    item
}
