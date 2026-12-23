// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `ActionListReader.addAction` /
//! `removeAction` (list-mutation API with full
//! renumbering) plus `ActionList.getIndexByAddress` /
//! `indexOf` / `getReferencesFor` helpers, needed by
//! the action cleaners.
//!
//! Documented deviations: Java identity maps
//! (`Map<Action, ...>`) port as index maps over the
//! current list (see `reader::list` doc); the plural
//! `addActions`/`removeActions` forms are not ported
//! (no caller in the ported cleaners); an empty list
//! or an out-of-range insert index returns `false`
//! where Java would throw.

use crate::graph::action::Action;
use crate::graph::action_list_fix::{get_container_lasts, get_jumps, refix_with, store_size};
use crate::graph::action_special::ActionEnd;
use crate::graph::action_wire::swf4::jump_if::{ActionIf, ActionJump};
use crate::graph::container_helpers::container_sizes;

type ActionBox = Box<dyn Action>;

/// Java `getIndexByAddress` (binary search, `-1` when
/// no action starts at the address).
#[must_use]
pub fn get_index_by_address(actions: &[ActionBox], address: i64) -> i32 {
    let mut min: i64 = 0;
    let mut max: i64 = i64::try_from(actions.len()).unwrap_or(i64::MAX) - 1;
    while max >= min {
        let mid = usize::try_from(i64::midpoint(min, max)).unwrap_or(0);
        let mid_value = actions.get(mid).map_or(0, |action| action.get_address());
        if mid_value == address {
            return i32::try_from(mid).unwrap_or(i32::MAX);
        }
        if mid_value < address {
            min = i64::try_from(mid).unwrap_or(i64::MAX) + 1;
        } else {
            max = i64::try_from(mid).unwrap_or(i64::MAX) - 1;
        }
    }
    -1
}

/// Identity key of a boxed action (Java object
/// identity; heap-stable for list members).
#[must_use]
pub fn action_key(action: &dyn Action) -> usize {
    std::ptr::addr_of!(*action).cast::<()>() as usize
}

/// Java `indexOf` (identity; `-1` when absent).
#[must_use]
pub fn index_of_action(actions: &[ActionBox], action: &dyn Action) -> i32 {
    let key = action_key(action);
    for (index, boxed) in actions.iter().enumerate() {
        if action_key(boxed.as_ref()) == key {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    -1
}

/// Index of the list member with the given identity
/// key (Java `indexOf` by captured identity).
#[must_use]
pub fn index_of_key(actions: &[ActionBox], key: usize) -> i32 {
    for (index, boxed) in actions.iter().enumerate() {
        if action_key(boxed.as_ref()) == key {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    -1
}

/// Java `getReferencesFor(target)`: indices of actions
/// referencing the target (jump/if by target address,
/// stores by position, containers by part end).
#[must_use]
pub fn references_for(actions: &[ActionBox], target_index: usize) -> Vec<usize> {
    let Some(target) = actions.get(target_index) else {
        return Vec::new();
    };
    let target_address = target.get_address();
    let target_idx = i32::try_from(target_index).unwrap_or(i32::MAX);
    let mut ret = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        let any = action.as_any();
        if let Some(jump) = any.downcast_ref::<ActionJump>() {
            if jump.get_target_address() == target_address {
                ret.push(index);
            }
        } else if let Some(if_action) = any.downcast_ref::<ActionIf>() {
            if if_action.get_target_address() == target_address {
                ret.push(index);
            }
        } else if let Some(size) = store_size(action.as_ref()) {
            let idx = i32::try_from(index).unwrap_or(i32::MAX);
            if target_idx == idx + size {
                ret.push(index);
            }
        } else if container_sizes(action.as_ref()).is_some() {
            let mut reference = action.get_address() + i64::from(action.get_total_action_length());
            let sizes = container_sizes(action.as_ref()).unwrap_or_default();
            for size in sizes {
                reference += size;
                if target_address == reference {
                    ret.push(index);
                    break;
                }
            }
        }
    }
    ret
}

/// Shifts an old-coords index to post-removal coords
/// (the removed index maps to `None`).
fn shift_after_remove(old: Option<usize>, removed: usize) -> Option<usize> {
    match old {
        Some(index) if index < removed => Some(index),
        Some(index) if index > removed => Some(index - 1),
        _ => None,
    }
}

/// Java `removeAction(actions, index, removeWhenLast)`.
pub fn remove_action(
    actions: &mut Vec<ActionBox>,
    charset: &str,
    index: usize,
    remove_when_last: bool,
) -> bool {
    if index >= actions.len() {
        return false;
    }
    let start_ip = actions[0].get_address();
    let last = actions[actions.len() - 1].as_ref();
    let end_address = last.get_address() + i64::from(last.get_total_action_length());

    let lasts = get_container_lasts(actions);
    let jumps = get_jumps(actions);

    let prev = if index > 0 { Some(index - 1) } else { None };
    let next = if index + 1 < actions.len() {
        Some(index + 1)
    } else {
        None
    };
    for (_, last_indices) in &lasts {
        if last_indices.contains(&Some(index)) && !remove_when_last {
            return false;
        }
    }
    let lasts: Vec<(usize, Vec<Option<usize>>)> = lasts
        .iter()
        .filter(|(container, _)| *container != index)
        .map(|(container, last_indices)| {
            (
                shift_after_remove(Some(*container), index).unwrap_or(0),
                last_indices
                    .iter()
                    .map(|last| {
                        if *last == Some(index) {
                            prev
                        } else {
                            shift_after_remove(*last, index)
                        }
                    })
                    .collect(),
            )
        })
        .collect();
    let jumps: Vec<Option<usize>> = jumps
        .iter()
        .map(|target| {
            if *target == Some(index) {
                next
            } else {
                shift_after_remove(*target, index)
            }
        })
        .collect();

    actions.remove(index);
    refix_with(
        actions,
        &jumps,
        &lasts,
        charset,
        start_ip,
        Some(end_address),
    );
    true
}

/// Shifts an old-coords index to post-insert coords;
/// the appended temporary entry maps to the insert
/// position.
fn shift_after_insert(old: Option<usize>, index: usize, appended: usize) -> Option<usize> {
    match old {
        None => None,
        Some(position) if position == appended => Some(index),
        Some(position) if position < index => Some(position),
        Some(position) => Some(position + 1),
    }
}

/// Java `addAction(actions, index, action,
/// addToContainer, replaceJump)`.
pub fn add_action(
    actions: &mut Vec<ActionBox>,
    charset: &str,
    index: usize,
    action: ActionBox,
    add_to_container: bool,
    replace_jump: bool,
) -> bool {
    if actions.is_empty() || index > actions.len() {
        return false;
    }
    let start_ip = actions[0].get_address();
    let last_is_end = actions[actions.len() - 1]
        .as_any()
        .downcast_ref::<ActionEnd>()
        .is_some();
    if !last_is_end {
        let last = actions[actions.len() - 1].as_ref();
        let mut end = ActionEnd::new();
        end.set_address(last.get_address() + i64::from(last.get_total_action_length()));
        actions.push(Box::new(end));
    }
    let end_address = actions[actions.len() - 1].get_address();

    let lasts = get_container_lasts(actions);
    let mut temp: Vec<ActionBox> = actions.iter().map(|a| a.clone_action()).collect();
    temp.push(action.clone_action());
    let appended = temp.len() - 1;
    let temp_jumps = get_jumps(&temp);

    let insert_at = index.min(actions.len());
    let mut jumps: Vec<Option<usize>> = Vec::with_capacity(actions.len() + 1);
    for position in 0..=actions.len() {
        let old_position = match position.cmp(&insert_at) {
            std::cmp::Ordering::Less => position,
            std::cmp::Ordering::Equal => appended,
            std::cmp::Ordering::Greater => position - 1,
        };
        let target = temp_jumps.get(old_position).copied().flatten();
        let target = if replace_jump && target == Some(insert_at) {
            Some(insert_at)
        } else {
            shift_after_insert(target, insert_at, appended)
        };
        jumps.push(target);
    }
    let lasts: Vec<(usize, Vec<Option<usize>>)> = lasts
        .iter()
        .map(|(container, last_indices)| {
            (
                shift_after_insert(Some(*container), insert_at, appended).unwrap_or(0),
                last_indices
                    .iter()
                    .map(|last| {
                        if add_to_container && *last == Some(insert_at) {
                            Some(insert_at)
                        } else {
                            shift_after_insert(*last, insert_at, appended)
                        }
                    })
                    .collect(),
            )
        })
        .collect();

    actions.insert(insert_at, action);
    refix_with(
        actions,
        &jumps,
        &lasts,
        charset,
        start_ip,
        Some(end_address),
    );
    true
}
