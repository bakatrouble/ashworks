// SPDX-License-Identifier: LGPL-3.0-or-later
//! Backward literal-run analysis and fake-name
//! cleanup (Java `ActionDeobfuscator`
//! `getSinglePushValue` / `getUnproductivePushStarts`
//! / `addUnproductiveAssignmentStarts` /
//! `getPushValues` / `removeObfuscatedUnusedVariables`;
//! split for the <400-line layout limit).

use std::collections::{HashMap, HashSet};

use crate::flash::EcmaValue;
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::ScriptValue;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::{
    ActionDefineLocal, ActionInitArray, ActionInitObject, ActionNewObject,
};

use super::pools::is_literal_script_value;
use super::{is_fake_name, push_value_to_string};

/// Push value at an item resolved through its
/// known pool (Java `getSinglePushValue`).
pub(super) fn get_single_push_value(
    fast: &FastActionList,
    item: usize,
    pools: &HashMap<usize, Option<ActionConstantPool>>,
) -> Option<ScriptValue> {
    let push = fast
        .item(item)
        .action
        .as_any()
        .downcast_ref::<ActionPush>()?;
    if push.values.len() != 1 {
        return None;
    }
    match &push.values[0] {
        PushValue::Constant(index) => {
            let pool = pools.get(&item).and_then(|pool| pool.as_ref())?;
            let pooled = usize::try_from(index.index)
                .ok()
                .and_then(|i| pool.constant_pool.get(i))?;
            Some(ScriptValue::Ecma(EcmaValue::Str(pooled.clone())))
        }
        PushValue::Register(_) => None,
        literal => Some(ScriptValue::Ecma(
            crate::flash::action::execute::literal_to_ecma(literal),
        )),
    }
}

/// Literal starts that cannot produce a result
/// before interpretation stops (Java
/// `getUnproductivePushStarts`).
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::float_cmp,
    reason = "Java double count arithmetic ported as written"
)]
pub(super) fn get_unproductive_push_starts(
    fast: &FastActionList,
    pools: &HashMap<usize, Option<ActionConstantPool>>,
) -> HashSet<usize> {
    let mut result: HashSet<usize> = HashSet::new();
    let live = fast.live_indices();
    if live.is_empty() {
        return result;
    }
    let mut required_values: i64 = 0;
    let mut stops_at_constructor = false;
    let mut remaining = live.len();
    let mut pos = i32::try_from(live.len()).unwrap_or(i32::MAX) - 1;
    while remaining > 0 && pos >= 0 {
        let item = live[usize::try_from(pos).unwrap_or(usize::MAX)];
        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if let Some(push) = any.downcast_ref::<ActionPush>()
            && push.values.len() == 1
        {
            if stops_at_constructor || required_values > 1 {
                result.insert(item);
            }
            required_values = (required_values - 1).max(0);
            remaining -= 1;
            pos -= 1;
            continue;
        }
        if remaining > 1 && pos >= 1 {
            let prev_item = live[usize::try_from(pos - 1).unwrap_or(usize::MAX)];
            let is_init = any.downcast_ref::<ActionInitArray>().is_some()
                || any.downcast_ref::<ActionInitObject>().is_some();
            if is_init
                && let Some(count_push) = fast
                    .item(prev_item)
                    .action
                    .as_any()
                    .downcast_ref::<ActionPush>()
                && count_push.values.len() == 1
            {
                let count = match &count_push.values[0] {
                    PushValue::Int(number) => Some(*number as f64),
                    PushValue::Double(number) => Some(*number),
                    PushValue::Float(number) => Some(f64::from(*number)),
                    _ => None,
                };
                let slots_per_item: i64 = if any.downcast_ref::<ActionInitObject>().is_some() {
                    2
                } else {
                    1
                };
                if let Some(count) = count
                    && count >= 0.0
                    && count <= f64::from(i32::MAX / i32::try_from(slots_per_item).unwrap_or(1))
                    && count == count.floor()
                {
                    // Walk backwards through nested
                    // initializers (Java comment).
                    required_values = count as i64 * slots_per_item + (required_values - 1).max(0);
                    pos -= 1;
                    remaining -= 1;
                    if stops_at_constructor || required_values > 0 {
                        result.insert(live[usize::try_from(pos).unwrap_or(usize::MAX)]);
                    }
                    remaining -= 1;
                    pos -= 1;
                    continue;
                }
            }
        }
        // Do not carry stack requirements across
        // branches or operations (Java comment).
        required_values = 0;
        stops_at_constructor = any.downcast_ref::<ActionNewObject>().is_some();
        remaining -= 1;
        pos -= 1;
    }
    add_unproductive_assignment_starts(fast, pools, &mut result);
    result
}

/// Terminal distinct literal assignments are
/// already minimal (Java
/// `addUnproductiveAssignmentStarts`).
pub(super) fn add_unproductive_assignment_starts(
    fast: &FastActionList,
    pools: &HashMap<usize, Option<ActionConstantPool>>,
    result: &mut HashSet<usize>,
) {
    let live = fast.live_indices();
    if live.is_empty() {
        return;
    }
    let mut names: HashSet<String> = HashSet::new();
    let mut literal_suffix = false;
    let mut remaining = live.len();
    let mut pos = i32::try_from(live.len()).unwrap_or(i32::MAX) - 1;
    while remaining > 0 && pos >= 0 {
        let item = live[usize::try_from(pos).unwrap_or(usize::MAX)];
        let action = fast.item(item).action.as_ref();
        let any = action.as_any();
        if any.downcast_ref::<ActionEnd>().is_some() {
            literal_suffix = true;
            names.clear();
            remaining -= 1;
            pos -= 1;
            continue;
        }
        if literal_suffix
            && remaining > 2
            && pos >= 2
            && any
                .downcast_ref::<crate::flash::action::swf4::ActionSetVariable>()
                .is_some()
        {
            let prev_item = live[usize::try_from(pos - 1).unwrap_or(usize::MAX)];
            let prev_prev_item = live[usize::try_from(pos - 2).unwrap_or(usize::MAX)];
            let prev_is_push = fast
                .item(prev_item)
                .action
                .as_any()
                .downcast_ref::<ActionPush>()
                .is_some();
            let prev_prev_is_push = fast
                .item(prev_prev_item)
                .action
                .as_any()
                .downcast_ref::<ActionPush>()
                .is_some();
            if prev_is_push && prev_prev_is_push {
                let value = get_single_push_value(fast, prev_item, pools);
                let name = get_single_push_value(fast, prev_prev_item, pools);
                if let Some(ScriptValue::Ecma(EcmaValue::Str(name))) = name
                    && value.as_ref().is_some_and(is_literal_script_value)
                    && names.insert(name)
                {
                    // Re-emitting needs at least the same
                    // three instructions each (Java comment).
                    pos -= 2;
                    remaining -= 2;
                    result.insert(live[usize::try_from(pos).unwrap_or(usize::MAX)]);
                    remaining -= 1;
                    pos -= 1;
                    continue;
                }
            }
        }
        // A read, branch, computation or repeated
        // name may allow folding (Java comment).
        literal_suffix = false;
        names.clear();
        remaining -= 1;
        pos -= 1;
    }
}

/// Push-string use counts (Java `getPushValues`).
pub(super) fn get_push_values(fast: &FastActionList) -> HashMap<String, i32> {
    let mut ret: HashMap<String, i32> = HashMap::new();
    for index in fast.live_indices() {
        if let Some(push) = fast
            .item(index)
            .action
            .as_any()
            .downcast_ref::<ActionPush>()
        {
            for value in push.values.iter() {
                let text = push_value_to_string(value, push.constant_pool.as_deref());
                let count = ret.get(&text).copied().unwrap_or(0);
                ret.insert(text, count + 1);
            }
        }
    }
    ret
}

/// Removes `Push name; Push value; DefineLocal`
/// triples for fake names used exactly once
/// (Java `removeObfuscatedUnusedVariables`).
#[expect(
    clippy::similar_names,
    reason = "Java a/a1/a2 iterator locals ported as written"
)]
pub(super) fn remove_obfuscated_unused_variables(fast: &mut FastActionList) -> bool {
    if fast.is_empty() {
        return false;
    }
    let push_values = get_push_values(fast);
    let mut ret = false;
    let mut iterator = fast.iterator();
    while iterator.has_next() {
        let a_item = iterator.next_item();
        let (Some(a1_item), Some(a2_item)) = (iterator.peek(0), iterator.peek(1)) else {
            break;
        };
        let a_any = iterator.action_of(a_item).as_any();
        let a1_any = iterator.action_of(a1_item).as_any();
        let a2_any = iterator.action_of(a2_item).as_any();
        let (Some(name_push), Some(value_push)) = (
            a_any.downcast_ref::<ActionPush>(),
            a1_any.downcast_ref::<ActionPush>(),
        ) else {
            continue;
        };
        if a2_any.downcast_ref::<ActionDefineLocal>().is_some()
            && name_push.values.len() == 1
            && value_push.values.len() == 1
        {
            let str_name =
                push_value_to_string(&name_push.values[0], name_push.constant_pool.as_deref());
            if is_fake_name(&str_name) && push_values.get(&str_name) == Some(&1) {
                iterator.remove();
                iterator.next_item();
                iterator.remove();
                iterator.next_item();
                iterator.remove();
                ret = true;
            }
        }
    }
    ret
}
