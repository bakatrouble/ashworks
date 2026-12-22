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
    ExecuteWalk, execute_advance, execute_capture, execute_loop_entry, execute_pre_actions,
    execute_push_unresolved, execute_whitelist,
};
use super::results::ExecutionResult;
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
    let mut walk = ExecuteWalk {
        fast,
        local_data,
        result,
        fake_functions,
        use_variables,
        starts_at_entry,
        loop_headers,
        instructions_processed: 0,
        skipped_instructions: 0,
        last_constant_pool: None,
        flags: 2,
        entered_loops: HashSet::new(),
    };

    loop {
        if execute_loop_entry(&mut walk, item) {
            break;
        }

        let action = walk.fast.item(item).action.as_ref();
        let any = action.as_any();
        if execute_push_unresolved(&walk, any) {
            return item;
        }

        let is_pop = any.downcast_ref::<ActionPop>().is_some();
        if execute_whitelist(&mut walk, item, action, any, is_pop) {
            break;
        }

        if execute_pre_actions(&mut walk, action, any) {
            break;
        }

        if let Some(push) = any.downcast_ref::<ActionPush>() {
            walk.instructions_processed += i32::try_from(push.values.len()).unwrap_or(i32::MAX) - 1;
        }
        if any.downcast_ref::<ActionPushDuplicate>().is_some() {
            walk.set_push_duplicate_before(true);
        } else if any.downcast_ref::<ActionIf>().is_none()
            && any.downcast_ref::<ActionJump>().is_none()
            && any.downcast_ref::<ActionNot>().is_none()
        {
            walk.set_push_duplicate_before(false);
        }

        let is_end = any.downcast_ref::<ActionEnd>().is_some();
        if execute_advance(&mut walk, &mut item, any, is_end) {
            break;
        }

        if execute_capture(&mut walk, item, any, is_end, is_pop) {
            break;
        }

        if walk.jumped_here() {
            let prev = walk.fast.item(item).prev;
            let prev_item = walk.fast.item(prev);
            if prev_item.is_container_last_action() {
                let containers: Vec<usize> = prev_item.last_action_of.clone();
                let blocked = !walk.starts_at_entry
                    || containers.iter().any(|container| {
                        !can_skip_container_boundary_at_entry(
                            walk.fast.item(*container).action.as_ref(),
                        )
                    });
                if blocked {
                    break;
                }
            }
        }

        if any.downcast_ref::<ActionReturn>().is_some() {
            walk.result
                .result_value
                .clone_from(&walk.local_data.return_value);
            break;
        }
        if any.downcast_ref::<ActionJump>().is_some() {
            walk.set_jump_found();
        }
    }
    item
}
