// SPDX-License-Identifier: LGPL-3.0-or-later
//! `readActionList` entry points (Java
//! `ActionListReader.readActionList` /
//! `getOriginalActions`): run the jump-queue read,
//! append a trailing End, apply `fixActionList` and
//! insert the entry deobfuscate-jump when needed.

use std::collections::{BTreeMap, HashMap};

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::special::{ActionDeobfuscateJump, ActionEnd};
use crate::flash::swf_input_stream::SwfInputStream;

use super::UTF8_CHARSET;
use super::fix::{fix_action_list, get_container_lasts, get_jumps, refix};
use super::list::read_at_pos;

type ActionBox = Box<dyn Action>;

/// Reads a jump-queue action list (Java
/// `ActionListReader.readActionList` without the
/// boolean-context/plugin/deobfuscator hooks).
#[must_use]
pub fn read_action_list(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    start_ip: i64,
    end_ip: i64,
) -> ActionList {
    let mut actions: BTreeMap<i64, ActionBox> = BTreeMap::new();
    let mut next_offsets: HashMap<i64, i64> = HashMap::new();
    let mut visited: Vec<i64> = Vec::new();
    let entry = read_at_pos(
        sis,
        version,
        &mut actions,
        &mut next_offsets,
        start_ip,
        start_ip,
        end_ip,
        &mut visited,
        None,
        None,
    );
    if actions.is_empty() {
        return ActionList::new(UTF8_CHARSET, version);
    }
    let Some(last_address) = actions.keys().next_back().copied() else {
        return ActionList::new(UTF8_CHARSET, version);
    };
    let last_is_end = actions
        .get(&last_address)
        .is_some_and(|action| action.action_code() == 0);
    if !last_is_end {
        let mut end = ActionEnd::new();
        let end_address = next_offsets
            .get(&last_address)
            .copied()
            .unwrap_or(last_address + 1);
        end.set_address(end_address);
        actions.insert(end_address, Box::new(end));
        next_offsets.insert(end_address, end_address + 1);
    }
    let values: Vec<ActionBox> = actions.into_values().collect();
    let mut list = fix_action_list(
        values,
        Some(&next_offsets),
        UTF8_CHARSET,
        version,
        Vec::new(),
    );
    if let Some(entry_address) = entry
        && !list.actions.is_empty()
        && list.actions[0].get_address() != entry_address
    {
        insert_entry_jump(&mut list, entry_address);
    }
    list
}

/// Entry `ActionDeobfuscateJump` insertion (Java
/// `readActionList` tail via `addAction(0, jump)`).
fn insert_entry_jump(list: &mut ActionList, entry_address: i64) {
    let charset = list.charset.clone();
    let lasts = get_container_lasts(&list.actions);
    let mut jump = ActionDeobfuscateJump::new(0, &charset);
    let jump_total = i64::from(jump.jump.get_total_action_length());
    jump.jump
        .set_jump_offset(i32::try_from(entry_address - jump_total).unwrap_or(i32::MAX));
    // Jumps over the temp list (originals + jump last).
    let temp_len = list.actions.len();
    let jumps: Vec<Option<usize>> = {
        let mut refs: Vec<&dyn Action> = list
            .actions
            .iter()
            .map(std::convert::AsRef::as_ref)
            .collect();
        refs.push(&jump);
        let boxed_refs: Vec<ActionBox> = refs.iter().map(|a| (*a).clone_box()).collect();
        get_jumps(&boxed_refs)
    };
    let mut vec_jumps: Vec<Option<usize>> = vec![None; temp_len + 1];
    for (key, value) in jumps.iter().enumerate().take(temp_len) {
        vec_jumps[key + 1] = value.map(|v| if v == temp_len { 0 } else { v + 1 });
    }
    let lasts_shifted: Vec<(usize, Vec<Option<usize>>)> = lasts
        .iter()
        .map(|(container, idxs)| {
            (
                container + 1,
                idxs.iter().map(|idx| idx.map(|i| i + 1)).collect(),
            )
        })
        .collect();
    list.actions.insert(0, Box::new(jump));
    refix(&mut list.actions, &vec_jumps, &lasts_shifted, &charset);
}

/// Java `ActionListReader.getOriginalActions`.
#[must_use]
pub fn get_original_actions(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    start_ip: i64,
    end_ip: i64,
) -> Vec<ActionBox> {
    let mut actions: BTreeMap<i64, ActionBox> = BTreeMap::new();
    let mut next_offsets: HashMap<i64, i64> = HashMap::new();
    let mut visited: Vec<i64> = Vec::new();
    read_at_pos(
        sis,
        version,
        &mut actions,
        &mut next_offsets,
        start_ip,
        start_ip,
        end_ip + 1,
        &mut visited,
        None,
        None,
    );
    actions.into_values().collect()
}

/// Reads a jump-queue action list from raw bytes
/// (addresses are 0-based stream offsets).
#[must_use]
pub fn read_action_list_from_bytes(data: &[u8], version: i32) -> ActionList {
    let mut sis = SwfInputStream::new(data);
    read_action_list(&mut sis, version, 0, -1)
}
