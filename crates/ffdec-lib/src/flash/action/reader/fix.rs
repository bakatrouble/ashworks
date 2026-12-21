// SPDX-License-Identifier: LGPL-3.0-or-later
//! `fixActionList` phases (Java `ActionListReader`
//! fix helpers): container lasts, jump targets,
//! length/address renumbering, jump offset fixup,
//! action stores and container sizes.

use std::collections::HashMap;

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::special::{ActionDeobfuscateJump, ActionStore};
use crate::flash::action::swf3::ActionWaitForFrame;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::wait::ActionWaitForFrame2;

use super::list::{container_sizes, header_len, is_jump_action, set_container_size};

type ActionBox = Box<dyn Action>;

/// Container last-action indices per container.
type Lasts = Vec<(usize, Vec<Option<usize>>)>;

/// `instanceof ActionIf/ActionJump` targets).
pub(crate) fn jump_target(action: &dyn Action) -> Option<i64> {
    let any = action.as_any();
    any.downcast_ref::<ActionIf>()
        .map(super::super::swf4::jump_if::ActionIf::get_target_address)
        .or_else(|| {
            any.downcast_ref::<ActionJump>()
                .map(super::super::swf4::jump_if::ActionJump::get_target_address)
        })
        .or_else(|| {
            any.downcast_ref::<ActionDeobfuscateJump>()
                .map(|deobfuscate| deobfuscate.jump.get_target_address())
        })
}

/// Jump target address for jump-like actions (Java
pub(crate) fn set_jump_offset(action: &mut dyn Action, offset: i64) {
    let offset32 = i32::try_from(offset).unwrap_or(i32::MAX);
    let any = action.as_any_mut();
    if let Some(if_action) = any.downcast_mut::<ActionIf>() {
        if_action.set_jump_offset(offset32);
    } else if let Some(jump) = any.downcast_mut::<ActionJump>() {
        jump.set_jump_offset(offset32);
    } else if let Some(deobfuscate) = any.downcast_mut::<ActionDeobfuscateJump>() {
        deobfuscate.jump.set_jump_offset(offset32);
    }
}

/// Store size for `ActionStore` actions.
pub(crate) fn store_size(action: &dyn Action) -> Option<i32> {
    let any = action.as_any();
    any.downcast_ref::<ActionWaitForFrame>()
        .map(super::super::special::ActionStore::get_store_size)
        .or_else(|| {
            any.downcast_ref::<ActionWaitForFrame2>()
                .map(super::super::special::ActionStore::get_store_size)
        })
}

/// Java `getNearAddress` (binary search).
fn get_near_address(actions: &[ActionBox], address: i64, next: bool) -> i64 {
    let mut min: i64 = 0;
    let mut max: i64 = i64::try_from(actions.len()).unwrap_or(i64::MAX) - 1;
    while max >= min {
        let mid = usize::try_from(i64::midpoint(min, max)).unwrap_or(0);
        let mid_value = actions.get(mid).map_or(0, |action| action.get_address());
        if mid_value == address {
            return address;
        }
        if mid_value < address {
            min = i64::try_from(mid).unwrap_or(i64::MAX) + 1;
        } else {
            max = i64::try_from(mid).unwrap_or(i64::MAX) - 1;
        }
    }
    if next {
        usize::try_from(min)
            .ok()
            .and_then(|index| actions.get(index))
            .map_or(-1, |action| action.get_address())
    } else if max >= 0 {
        usize::try_from(max)
            .ok()
            .and_then(|index| actions.get(index))
            .map_or(-1, |action| action.get_address())
    } else {
        -1
    }
}

/// First index at an address (Java `getByAddress`).
fn index_by_address(actions: &[ActionBox], address: i64) -> Option<usize> {
    actions
        .iter()
        .position(|action| action.get_address() == address)
}

/// Container last-action indices per container
/// (Java `getContainerLastActions`).
pub(crate) fn get_container_lasts(actions: &[ActionBox]) -> Lasts {
    let mut ret = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        if let Some(sizes) = container_sizes(action.as_ref()) {
            let mut end_address = action.get_address() + header_len(action.as_ref());
            let mut lasts = Vec::new();
            for size in sizes {
                end_address += size;
                let last_address = get_near_address(actions, end_address - 1, false);
                lasts.push(match last_address {
                    -1 => None,
                    address => index_by_address(actions, address),
                });
            }
            ret.push((index, lasts));
        }
    }
    ret
}

/// Jump/store targets by index (Java `getJumps`).
pub(crate) fn get_jumps(actions: &[ActionBox]) -> Vec<Option<usize>> {
    let mut first_at: HashMap<i64, usize> = HashMap::new();
    for (index, action) in actions.iter().enumerate() {
        first_at.entry(action.get_address()).or_insert(index);
    }
    let mut jumps: Vec<Option<usize>> = vec![None; actions.len()];
    for (index, action) in actions.iter().enumerate() {
        if let Some(target) = jump_target(action.as_ref()) {
            if target >= 0 {
                jumps[index] = first_at.get(&target).copied();
            }
        } else if let Some(store_size) = store_size(action.as_ref()) {
            let mut target_index = index;
            let mut resolved: Option<usize> = None;
            for _ in 0..=store_size {
                let next_address = actions[target_index].get_address()
                    + i64::from(actions[target_index].get_total_action_length());
                if let Some(next) = first_at.get(&next_address) {
                    target_index = *next;
                    resolved = Some(target_index);
                } else {
                    resolved = None;
                    break;
                }
            }
            jumps[index] = resolved;
        }
    }
    jumps
}

/// Java `updateActionLengths`.
fn update_action_lengths(actions: &mut [ActionBox]) {
    for action in actions.iter_mut() {
        let content = action.content_bytes_length();
        action.action_base_mut().update_length(content);
    }
}

/// Java `updateAddresses` (from `start_ip`; non-last
/// End counts as a deobfuscate jump placeholder).
fn update_addresses(actions: &mut [ActionBox], start_ip: i64, charset: &str) {
    let mut address: i64 = start_ip;
    let last_index = actions.len().saturating_sub(1);
    for (index, action) in actions.iter_mut().enumerate() {
        action.set_address(address);
        let mut length = i64::from(action.get_total_action_length());
        if index != last_index && action.action_code() == 0 {
            length = i64::from(
                ActionDeobfuscateJump::new(0, charset)
                    .jump
                    .get_total_action_length(),
            );
        }
        address += length;
    }
}

/// Java `updateJumps` (End replacement + offset fixup).
fn update_jumps(
    actions: &mut [ActionBox],
    jumps: &[Option<usize>],
    end_address: i64,
    charset: &str,
) {
    let last_index = actions.len().saturating_sub(1);
    for action in actions.iter_mut().take(last_index) {
        if action.action_code() == 0 {
            let mut jump = ActionDeobfuscateJump::new(0, charset);
            jump.jump.set_address(action.get_address());
            *action = Box::new(jump);
        }
    }
    let offsets: Vec<Option<i64>> = actions
        .iter()
        .enumerate()
        .map(|(index, action)| {
            jump_target(action.as_ref())?;
            let target_address = jumps
                .get(index)
                .copied()
                .flatten()
                .map_or(end_address, |target| actions[target].get_address());
            Some(
                target_address - action.get_address() - i64::from(action.get_total_action_length()),
            )
        })
        .collect();
    for (index, action) in actions.iter_mut().enumerate() {
        if let Some(offset) = offsets[index] {
            set_jump_offset(action.as_mut(), offset);
        }
    }
}

/// Java `updateActionStores`.
fn update_action_stores(actions: &mut [ActionBox], jumps: &[Option<usize>]) {
    let mut first_at: HashMap<i64, usize> = HashMap::new();
    for (index, action) in actions.iter().enumerate() {
        first_at.entry(action.get_address()).or_insert(index);
    }
    for index in 0..actions.len() {
        if store_size(actions[index].as_ref()).is_none() {
            continue;
        }
        let target_after_store = jumps.get(index).copied().flatten();
        let mut store: Vec<ActionBox> = Vec::new();
        let mut current = index;
        loop {
            let next_address = actions[current].get_address()
                + i64::from(actions[current].get_total_action_length());
            let Some(next) = first_at.get(&next_address).copied() else {
                break;
            };
            if Some(next) == target_after_store {
                break;
            }
            store.push(actions[next].clone_action());
            current = next;
        }
        let any = actions[index].as_any_mut();
        if let Some(wait) = any.downcast_mut::<ActionWaitForFrame>() {
            wait.set_store(store);
        } else if let Some(wait2) = any.downcast_mut::<ActionWaitForFrame2>() {
            wait2.set_store(store);
        }
    }
}

/// Java `updateContainerSizes`.
fn update_container_sizes(actions: &mut [ActionBox], lasts: &[(usize, Vec<Option<usize>>)]) {
    for (container_index, last_indices) in lasts {
        let start0 = actions[*container_index].get_address()
            + header_len(actions[*container_index].as_ref());
        let mut start = start0;
        for (part, last) in last_indices.iter().enumerate() {
            let Some(last_index) = last else {
                continue;
            };
            let last_action = &actions[*last_index];
            let length = last_action.get_address()
                + i64::from(last_action.get_total_action_length())
                - start;
            set_container_size(actions[*container_index].as_mut(), part, length);
            start += length;
        }
    }
}

/// Lengths/addresses/jumps/stores/sizes pipeline
/// shared by `fixActionList` and entry-jump insertion.
pub(crate) fn refix(
    actions: &mut [ActionBox],
    jumps: &[Option<usize>],
    lasts: &[(usize, Vec<Option<usize>>)],
    charset: &str,
) {
    if actions.is_empty() {
        return;
    }
    refix_with(actions, jumps, lasts, charset, 0, None);
}

/// Lengths/addresses/jumps/stores/sizes pipeline with
/// an explicit start address and jump-fallback end
/// address (Java `addAction`/`removeAction` call
/// `updateAddresses(actions, startIp, ...)` and pass
/// the pre-edit end address to `updateJumps`).
pub(crate) fn refix_with(
    actions: &mut [ActionBox],
    jumps: &[Option<usize>],
    lasts: &[(usize, Vec<Option<usize>>)],
    charset: &str,
    start_ip: i64,
    end_address: Option<i64>,
) {
    if actions.is_empty() {
        return;
    }
    update_action_lengths(actions);
    update_addresses(actions, start_ip, charset);
    let end_address = end_address.unwrap_or_else(|| actions[actions.len() - 1].get_address());
    update_jumps(actions, jumps, end_address, charset);
    update_action_stores(actions, jumps);
    update_container_sizes(actions, lasts);
}

/// Java `ActionListReader.fixActionList`.
#[must_use]
#[expect(
    clippy::implicit_hasher,
    reason = "callers pass the reader's RandomState map (Java HashMap)"
)]
pub fn fix_action_list(
    actions_in: Vec<ActionBox>,
    next_offsets: Option<&HashMap<i64, i64>>,
    charset: &str,
    version: i32,
    file_data: Vec<u8>,
) -> ActionList {
    let lasts_orig = get_container_lasts(&actions_in);
    let (mut ret, lasts): (Vec<ActionBox>, Lasts) = if let Some(offsets) = next_offsets {
        let total = actions_in.len();
        let mut ret: Vec<ActionBox> = Vec::new();
        let mut orig_ids: Vec<usize> = Vec::new();
        let mut replacements: HashMap<usize, usize> = HashMap::new();
        let mut iter = actions_in.into_iter();
        let mut index = 0usize;
        while index < total {
            let Some(action) = iter.next() else {
                break;
            };
            let action_address = action.get_address();
            let is_exit = action.action_is_exit();
            let is_jump = is_jump_action(action.as_ref());
            ret.push(action);
            orig_ids.push(index);
            index += 1;
            if index < total
                && let Some(next_address) = offsets.get(&action_address).copied()
                && iter
                    .as_slice()
                    .first()
                    .is_some_and(|next| next.get_address() != next_address)
                && !is_exit
                && !is_jump
            {
                let mut jump = ActionDeobfuscateJump::new(0, charset);
                jump.jump.set_address(action_address);
                let size = i64::from(jump.jump.get_total_action_length());
                jump.jump.set_jump_offset(
                    i32::try_from(next_address - action_address - size).unwrap_or(i32::MAX),
                );
                replacements.insert(index - 1, ret.len());
                ret.push(Box::new(jump));
                orig_ids.push(usize::MAX);
            }
        }
        let resolve = |_ret: &Vec<ActionBox>, orig_ids: &[usize], orig: usize| -> Option<usize> {
            if let Some(replacement) = replacements.get(&orig) {
                Some(*replacement)
            } else {
                orig_ids.iter().position(|id| *id == orig)
            }
        };
        let lasts: Lasts = lasts_orig
            .iter()
            .map(|(container, idxs)| {
                (
                    resolve(&ret, &orig_ids, *container).unwrap_or(0),
                    idxs.iter()
                        .map(|idx| idx.and_then(|i| resolve(&ret, &orig_ids, i)))
                        .collect(),
                )
            })
            .collect();
        (ret, lasts)
    } else {
        let lasts = lasts_orig.clone();
        (actions_in, lasts)
    };
    let jumps = get_jumps(&ret);
    refix(&mut ret, &jumps, &lasts, charset);
    ActionList {
        actions: ret,
        charset: charset.to_string(),
        version,
        deobfuscation_mode: 0,
        file_data,
    }
}
