// SPDX-License-Identifier: LGPL-3.0-or-later
//! Result replacement construction (Java
//! `replaceExecutionResult` /
//! `replaceExecutionResultCandidate` /
//! `preserveLoopEntry` / `getLoopHeaders` /
//! `appendLiteral` / `isLiteralPushValue`):
//! folds a captured constant execution prefix
//! back into literal actions plus a jump to the
//! stop item, when provably smaller.

use std::collections::{HashSet, VecDeque};

use crate::flash::EcmaValue;
use crate::flash::action::action::{Action, ActionBase};
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::local_data_area::ScriptValue;
use crate::flash::action::script_value::value_own_members;
use crate::flash::action::swf4::ActionSetVariable;
use crate::flash::action::swf4::jump_if::ActionJump;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::{ActionDefineLocal, ActionInitArray, ActionInitObject};

use super::is_container_action;
use super::pools::is_literal_script_value;
use super::results::ExecutionResult;

/// Whether a script value can be re-emitted as
/// a literal push (Java `isLiteralPushValue` =
/// `ActionPush.isValidValue` minus registers and
/// constant indexes; execute values are already
/// resolved primitives/objects).
#[must_use]
pub fn is_literal_push_value(value: &ScriptValue) -> bool {
    is_literal_script_value(value)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "integral-guarded cast mirrors the Java Long push"
)]
fn literal_push(value: &ScriptValue, charset: &str) -> Box<dyn Action> {
    let push_value = match value {
        ScriptValue::Ecma(EcmaValue::Str(text)) => PushValue::Str(text.clone()),
        // Java stack numbers from int pushes are
        // `Long`s; integral i32-range numbers emit
        // as int pushes (Java `ActionPush(Long)`).
        ScriptValue::Ecma(EcmaValue::Number(number))
            if number.fract() == 0.0
                && *number >= f64::from(i32::MIN)
                && *number <= f64::from(i32::MAX) =>
        {
            PushValue::Int(*number as i64)
        }
        ScriptValue::Ecma(EcmaValue::Number(number)) => PushValue::Double(*number),
        ScriptValue::Ecma(EcmaValue::Bool(flag)) => PushValue::Bool(*flag),
        ScriptValue::Ecma(EcmaValue::Null) => PushValue::Null,
        _ => PushValue::Undefined,
    };
    Box::new(ActionPush {
        base: ActionBase::new(0x96, push_value.content_bytes_length(), charset),
        values: std::rc::Rc::from(vec![push_value]),
        replacement: None,
        constant_pool: None,
    })
}

fn count_push(count: i64, charset: &str) -> Box<dyn Action> {
    let push_value = PushValue::Int(count);
    Box::new(ActionPush {
        base: ActionBase::new(0x96, push_value.content_bytes_length(), charset),
        values: std::rc::Rc::from(vec![push_value]),
        replacement: None,
        constant_pool: None,
    })
}

fn object_cell_key(value: &ScriptValue) -> Option<usize> {
    match value {
        ScriptValue::Object(cell) => Some(std::rc::Rc::as_ptr(cell) as usize),
        ScriptValue::Array(cell) => Some(std::rc::Rc::as_ptr(cell) as usize),
        _ => None,
    }
}

fn has_non_literal_state(value: &ScriptValue) -> bool {
    match value {
        ScriptValue::Object(cell) => cell.borrow().has_non_literal_state(),
        ScriptValue::Array(cell) => cell.borrow().object.has_non_literal_state(),
        _ => true,
    }
}

/// Appends literal-emitting actions for a value
/// (Java `appendLiteral`, iterative backwards
/// construction): exact `ActionScriptObject` /
/// `ActionScriptArray` values only, rejecting
/// shared references, cycles and inheritance
/// state.
#[expect(
    clippy::implicit_hasher,
    reason = "shared seen-objects set type mirrors the Java port"
)]
pub fn append_literal(
    output: &mut Vec<Box<dyn Action>>,
    value: &ScriptValue,
    seen_objects: &mut HashSet<usize>,
    charset: &str,
) -> bool {
    if is_literal_push_value(value) {
        output.push(literal_push(value, charset));
        return true;
    }
    let mut pending: Vec<ScriptValue> = vec![value.clone()];
    let mut reversed: Vec<Box<dyn Action>> = Vec::new();
    while let Some(item) = pending.pop() {
        if is_literal_push_value(&item) {
            reversed.push(literal_push(&item, charset));
            continue;
        }
        let Some(key) = object_cell_key(&item) else {
            return false;
        };
        // A literal cannot recreate shared
        // references, cycles or inheritance state.
        if !seen_objects.insert(key) || has_non_literal_state(&item) {
            return false;
        }
        if let ScriptValue::Array(cell) = &item {
            let (members_empty, length, values) = {
                let array = cell.borrow();
                (
                    array.object.get_own_members().is_empty(),
                    array.get_length(),
                    array.values.clone(),
                )
            };
            if !members_empty {
                return false;
            }
            reversed.push(Box::new(ActionInitArray::new()));
            reversed.push(count_push(i64::from(length), charset));
            for index in (0..length).rev() {
                let index = usize::try_from(index).unwrap_or(usize::MAX);
                pending.push(values[index].clone());
            }
        } else {
            let members = value_own_members(&item);
            reversed.push(Box::new(ActionInitObject::new()));
            reversed.push(count_push(
                i64::try_from(members.len()).unwrap_or(i64::MAX),
                charset,
            ));
            for (name, member) in members.iter().rev() {
                pending.push(ScriptValue::Ecma(EcmaValue::Str(name.clone())));
                pending.push(member.clone());
            }
        }
    }
    reversed.reverse();
    output.extend(reversed);
    true
}

/// Loop headers: jump targets inside backward-
/// edge spans (Java `getLoopHeaders`, linear
/// sweep with a difference array).
#[must_use]
pub fn get_loop_headers(fast: &FastActionList) -> HashSet<usize> {
    let live = fast.live_indices();
    let mut positions: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (position, index) in live.iter().enumerate() {
        positions.insert(*index, position);
    }
    let mut spans = vec![0i32; live.len() + 1];
    for (position, index) in live.iter().enumerate() {
        if let Some(target) = fast.item(*index).get_jump_target()
            && let Some(&target_position) = positions.get(&target)
            && target_position <= position
        {
            spans[target_position] += 1;
            spans[position + 1] -= 1;
        }
    }
    let mut headers = HashSet::new();
    let mut active_spans: i32 = 0;
    for (position, index) in live.iter().enumerate() {
        active_spans += spans[position];
        if active_spans > 0 && fast.item(*index).is_jump_target() {
            headers.insert(*index);
        }
    }
    headers
}

/// Chooses a loop-entry capture when the shortcut
/// would still enter its cycle (Java
/// `preserveLoopEntry`).
#[must_use]
pub fn preserve_loop_entry(
    fast: &FastActionList,
    start: usize,
    result: &ExecutionResult,
    loop_entries: &[ExecutionResult],
) -> ExecutionResult {
    let mut headers: HashSet<usize> = HashSet::new();
    for entry in loop_entries {
        if let Some(entry_item) = entry.item
            && entry_item != start
            && entry.instructions_processed < result.instructions_processed
        {
            headers.insert(entry_item);
        }
    }
    if headers.is_empty() {
        return result.clone();
    }
    let Some(result_item) = result.item else {
        return result.clone();
    };
    let mut reachable: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<usize> = VecDeque::new();
    pending.push_back(result_item);
    while let Some(item) = pending.pop_back() {
        if !reachable.insert(item) {
            continue;
        }
        if item == start {
            continue;
        }
        let fast_item = fast.item(item);
        if let Some(target) = fast_item.get_jump_target() {
            pending.push_back(target);
        }
        let action = fast_item.action.as_ref();
        if !action.action_is_exit()
            && action.as_any().downcast_ref::<ActionJump>().is_none()
            && fast.last() != Some(item)
        {
            pending.push_back(fast_item.next);
        }
        if is_container_action(action)
            && let Some(lasts) = fast_item.get_container_last_actions()
        {
            let lasts: Vec<Option<usize>> = lasts.to_vec();
            for last_idx in lasts.into_iter().flatten() {
                if fast.last() != Some(last_idx) {
                    pending.push_back(fast.item(last_idx).next);
                }
            }
        }
    }
    for entry in loop_entries {
        if let Some(entry_item) = entry.item
            && headers.contains(&entry_item)
            && reachable.contains(&entry_item)
        {
            return entry.clone();
        }
    }
    result.clone()
}

/// Tries the trailing, main, then stack-only
/// candidates (Java `replaceExecutionResult`);
/// on success returns the cursor item the
/// caller's iterator should resume from.
#[must_use]
pub fn replace_execution_result(
    fast: &mut FastActionList,
    action_item: usize,
    result: &ExecutionResult,
    all_actions_reachable: bool,
    charset: &str,
) -> Option<usize> {
    if let Some(trailing) = &result.trailing_result
        && let Some(cursor) = replace_execution_result_candidate(
            fast,
            action_item,
            trailing,
            all_actions_reachable,
            &result.loop_entries,
            charset,
        )
    {
        return Some(cursor);
    }
    if let Some(cursor) = replace_execution_result_candidate(
        fast,
        action_item,
        result,
        all_actions_reachable,
        &result.loop_entries,
        charset,
    ) {
        return Some(cursor);
    }
    match &result.stack_only_result {
        Some(stack_only) => replace_execution_result_candidate(
            fast,
            action_item,
            stack_only,
            all_actions_reachable,
            &result.loop_entries,
            charset,
        ),
        None => None,
    }
}

fn replace_execution_result_candidate(
    fast: &mut FastActionList,
    action_item: usize,
    result_in: &ExecutionResult,
    all_actions_reachable: bool,
    loop_entries: &[ExecutionResult],
    charset: &str,
) -> Option<usize> {
    let result = preserve_loop_entry(fast, action_item, result_in, loop_entries);
    // Count each literal as at least one
    // instruction before constructing it.
    let mut min_replacement_count = 1
        + i32::try_from(result.stack.len()).unwrap_or(i32::MAX)
        + 3 * i32::try_from(result.variables.len()).unwrap_or(i32::MAX);
    if result.constant_pool.is_some() {
        min_replacement_count += 1;
    }
    if min_replacement_count >= result.max_skipped_instructions {
        return None;
    }
    let target_item = result.item?;

    let mut replacement: Vec<Box<dyn Action>> = Vec::new();
    let mut seen_objects: HashSet<usize> = HashSet::new();
    if let Some(pool) = &result.constant_pool {
        replacement.push(Box::new(ActionConstantPool::new(pool.clone(), charset)));
    }
    for (name, value) in &result.variables {
        if !append_literal(
            &mut replacement,
            &ScriptValue::Ecma(EcmaValue::Str(name.clone())),
            &mut seen_objects,
            charset,
        ) || !append_literal(&mut replacement, value, &mut seen_objects, charset)
        {
            return None;
        }
        if result.defines.contains(name) {
            replacement.push(Box::new(ActionDefineLocal::new()));
        } else {
            replacement.push(Box::new(ActionSetVariable::new()));
        }
    }
    for value in &result.stack {
        if !append_literal(&mut replacement, value, &mut seen_objects, charset) {
            return None;
        }
    }

    let new_instruction_count = i32::try_from(replacement.len()).unwrap_or(i32::MAX) + 1;
    if new_instruction_count >= result.max_skipped_instructions {
        return None;
    }
    let unreachable = fast.get_unreachable_action_count_fast(
        action_item,
        Some(target_item),
        all_actions_reachable,
    );
    if new_instruction_count >= result.min_skipped_instructions
        && new_instruction_count >= unreachable
    {
        return None;
    }

    let action_is_jump = fast
        .item(action_item)
        .action
        .as_any()
        .downcast_ref::<ActionJump>()
        .is_some();
    if replacement.is_empty() && action_is_jump {
        fast.set_jump_target(action_item, Some(target_item));
    } else {
        let previous = fast.item(action_item).prev;
        for action in replacement {
            fast.insert_item_before(action_item, action);
        }
        let jump_index =
            fast.insert_item_before(action_item, Box::new(ActionJump::new(0, charset)));
        fast.set_jump_target(jump_index, Some(target_item));
        let previous_next = fast.item(previous).next;
        fast.replace_jump_targets(action_item, Some(previous_next));
    }

    let prev_item = fast.item(action_item).prev;
    fast.remove_unreachable_actions();
    fast.remove_zero_jumps();
    Some(fast.item(fast.item(prev_item).next).next)
}
