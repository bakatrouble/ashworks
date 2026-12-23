// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constant-pool tracking and fake-function
//! harvesting (Java `ActionDeobfuscator`
//! `getConstantPool` / `getKnownConstantPools` /
//! `mergeConstantPool` / `getFakeFunctionResults`
//! / `markContainerActions`).
//!
//! Documented deviation: pool agreement is
//! compared by pool strings (Java compares
//! action identity; cloned pool actions in the
//! port have no stable identity).

use crate::flash::action::deobfuscation::action_deobfuscator::execute::{
    ExecuteActionsInputs, ExecuteActionsOutputs,
};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use crate::flash::action::script_value::value_to_ecma_primitive;
use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::stage::Stage;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};

use super::execute::execute_actions;
use super::is_container_action;
use super::results::ExecutionResult;
use super::{is_fake_name, is_store_action};

/// The single constant pool in the list, if
/// exactly one exists (Java `getConstantPool`).
#[must_use]
pub fn get_constant_pool(fast: &FastActionList) -> Option<ActionConstantPool> {
    let mut found: Option<ActionConstantPool> = None;
    for index in fast.live_indices() {
        if let Some(pool) = fast
            .item(index)
            .action
            .as_any()
            .downcast_ref::<ActionConstantPool>()
        {
            if found.is_some() {
                return None;
            }
            found = Some(pool.clone());
        }
    }
    found
}

fn pools_equal(left: Option<&ActionConstantPool>, right: Option<&ActionConstantPool>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(a), Some(b)) => a.constant_pool == b.constant_pool,
        _ => false,
    }
}

/// Merges a pool into the known-pools map,
/// widening to unknown (`None` value) on
/// disagreement (Java `mergeConstantPool`).
fn merge_constant_pool(
    pools: &mut HashMap<usize, Option<ActionConstantPool>>,
    pending: &mut VecDeque<usize>,
    item: usize,
    pool: Option<ActionConstantPool>,
) {
    match pools.get(&item) {
        None => {
            pools.insert(item, pool);
            pending.push_back(item);
        }
        Some(existing) => {
            if existing.is_some() && !pools_equal(existing.as_ref(), pool.as_ref()) {
                pools.insert(item, None);
                pending.push_back(item);
            }
        }
    }
}

/// Known constant pool per item by reachability
/// (Java `getKnownConstantPools`).
#[must_use]
pub fn get_known_constant_pools(
    fast: &FastActionList,
) -> HashMap<usize, Option<ActionConstantPool>> {
    let fallback = get_constant_pool(fast);
    // Their implicit skip edges are not recorded
    // as jump targets; retain the previous
    // conservative behavior (Java comment).
    let has_store_or_skip = fast.live_indices().iter().any(|&index| {
        let action = fast.item(index).action.as_ref();
        is_store_action(action) || is_skip_next_action(action.as_any())
    });
    if has_store_or_skip {
        let mut result = HashMap::new();
        for index in fast.live_indices() {
            result.insert(index, fallback.clone());
        }
        return result;
    }
    let mut result: HashMap<usize, Option<ActionConstantPool>> = HashMap::new();
    if fast.is_empty() {
        return result;
    }
    let Some(first) = fast.first() else {
        return result;
    };
    let Some(list_last) = fast.last() else {
        return result;
    };
    let mut pending: VecDeque<usize> = VecDeque::new();
    merge_constant_pool(&mut result, &mut pending, first, fallback.clone());
    while let Some(item) = pending.pop_front() {
        let mut pool = result.get(&item).cloned().unwrap_or_default();
        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if let Some(pool_action) = any.downcast_ref::<ActionConstantPool>() {
            pool = Some(pool_action.clone());
        } else if is_container_action(action) {
            // A function body has its own execution
            // range; with/try can leave through
            // handlers: do not infer pools across
            // container boundaries (Java comment).
            pool.clone_from(&fallback);
            if let Some(lasts) = fast.item(item).get_container_last_actions() {
                let lasts: Vec<Option<usize>> = lasts.to_vec();
                for last_idx in lasts.into_iter().flatten() {
                    if last_idx != list_last {
                        merge_constant_pool(
                            &mut result,
                            &mut pending,
                            fast.item(last_idx).next,
                            fallback.clone(),
                        );
                    }
                }
            }
        }
        if (any.downcast_ref::<ActionJump>().is_some() || any.downcast_ref::<ActionIf>().is_some())
            && let Some(target) = fast.item(item).get_jump_target()
        {
            merge_constant_pool(&mut result, &mut pending, target, pool.clone());
        }
        if !action.action_is_exit()
            && any.downcast_ref::<ActionJump>().is_none()
            && item != list_last
        {
            let next_pool = if fast.item(item).is_container_last_action() {
                fallback.clone()
            } else {
                pool
            };
            merge_constant_pool(&mut result, &mut pending, fast.item(item).next, next_pool);
        }
    }
    result
}

/// Marks a container's actions as not excluded
/// (and everything else excluded), returning
/// whether the container has inner items (Java
/// `markContainerActions`).
pub fn mark_container_actions(fast: &mut FastActionList, item: usize) -> bool {
    let Some(lasts) = fast.item(item).get_container_last_actions().map(Vec::from) else {
        return false;
    };
    let Some(Some(last_action_item)) = lasts.first() else {
        return false;
    };
    let last_action_item = *last_action_item;
    if last_action_item == item {
        return false;
    }
    fast.set_excluded_flags(true);
    let Some(last) = fast.last() else {
        return false;
    };
    let mut current = item;
    loop {
        fast.item_mut(current).excluded = false;
        current = fast.item(current).next;
        if current == last_action_item || current == last {
            break;
        }
    }
    fast.item_mut(current).excluded = false;
    true
}

/// Harvests fake-function results: define
/// functions with fake names and no parameters
/// whose bodies return literals (Java
/// `getFakeFunctionResults`); matched bodies are
/// removed from the list (Java
/// `removeIncludedActions` call inside).
#[must_use]
pub fn get_fake_function_results(fast: &mut FastActionList) -> HashMap<String, ScriptValue> {
    let mut results: HashMap<String, ScriptValue> = HashMap::new();
    let stage = Rc::new(RefCell::new(Stage::new(None)));
    let mut local_data = LocalDataArea::new(stage);
    let mut result = ExecutionResult::default();
    let loop_headers = super::replace::get_loop_headers(fast);
    for action_item in fast.live_indices() {
        let Some(def) = fast
            .item(action_item)
            .action
            .as_any()
            .downcast_ref::<ActionDefineFunction>()
        else {
            continue;
        };
        if !def.param_names.is_empty() || def.function_name.is_empty() {
            continue;
        }
        if !is_fake_name(&def.function_name) {
            continue;
        }
        let function_name = def.function_name.clone();
        result.clear();
        if mark_container_actions(fast, action_item) {
            local_data.clear();
            let first = fast.item(action_item).next;
            execute_actions(
                &ExecuteActionsInputs {
                    fast,
                    start_item: first,
                    constant_pool: None,
                    fake_functions: None::<&HashMap<String, ScriptValue>>,
                    use_variables: true,
                    starts_at_entry: false,
                    loop_headers: &loop_headers,
                },
                &mut ExecuteActionsOutputs {
                    local_data: &mut local_data,
                    result: &mut result,
                },
            );
            if let Some(value) = &result.result_value
                && is_literal_script_value(value)
            {
                let value = value.clone();
                results.insert(function_name, value);
                fast.remove_included_actions();
            }
        }
    }
    fast.set_excluded_flags(false);
    results
}

/// Whether a script value is a literal push
/// value (Java `isLiteralPushValue` over the
/// execute value domain: ECMA primitives with
/// the string/NUL constraint).
#[must_use]
pub fn is_literal_script_value(value: &ScriptValue) -> bool {
    match value_to_ecma_primitive(value) {
        crate::flash::EcmaValue::Str(text) => !text.contains('\0'),
        _ => matches!(value, ScriptValue::Ecma(_)),
    }
}
