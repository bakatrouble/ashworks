// SPDX-License-Identifier: LGPL-3.0-or-later
//! `readActionList` entry points (Java
//! `ActionListReader.readActionList` /
//! `getOriginalActions`): run the jump-queue read,
//! append a trailing End, apply `fixActionList` and
//! insert the entry deobfuscate-jump when needed.

use crate::flash::action::reader::list::{ReadAtPosInputs, ReadAtPosOutputs};
use std::collections::{BTreeMap, HashMap};

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::deobfuscation::ActionDeobfuscator;
use crate::flash::action::special::{ActionDeobfuscateJump, ActionEnd};
use crate::flash::helpers::swf_decompiler_plugin::fire_action_list_parsed;
use crate::flash::swf_input_stream::SwfInputStream;

use super::UTF8_CHARSET;
use super::boolean_context::BooleanReadContext;
use super::fix::{fix_action_list, get_container_lasts, get_jumps, refix};
use super::list::read_at_pos;

type ActionBox = Box<dyn Action>;

/// Reads a jump-queue action list (Java
/// `ActionListReader.readActionList` without the
/// boolean-context/plugin/deobfuscator hooks;
/// deobfuscation mode 0).
#[must_use]
pub fn read_action_list(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    start_ip: i64,
    end_ip: i64,
) -> ActionList {
    read_action_list_with_mode(sis, version, start_ip, end_ip, 0)
}

/// Reads a jump-queue action list with a
/// deobfuscation mode (Java `readActionList`
/// `deobfuscationMode` parameter): mode 1 runs
/// the boolean-context read (falling back to the
/// plain read on unsupported control flow), the
/// plugin fire, and the `ActionDeobfuscator`
/// pass. Documented deviation: the plugin fire
/// passes no `SWF` (the port stream carries
/// none), and the deobfuscator catch-all is
/// dropped (ported passes decline by returning
/// `false` instead of throwing).
#[must_use]
pub fn read_action_list_with_mode(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    start_ip: i64,
    end_ip: i64,
    deobfuscation_mode: i32,
) -> ActionList {
    let mut actions: BTreeMap<i64, ActionBox> = BTreeMap::new();
    let mut next_offsets: HashMap<i64, i64> = HashMap::new();
    let mut visited: Vec<i64> = Vec::new();
    let mut boolean_context = (deobfuscation_mode == 1).then(BooleanReadContext::new);
    let mut entry = read_at_pos(
        ReadAtPosInputs {
            sis,
            version,
            ip_in: start_ip,
            start_ip,
            end_ip,
        },
        ReadAtPosOutputs {
            actions: &mut actions,
            next_offsets: &mut next_offsets,
            visited_containers: &mut visited,
            outer_queue: None,
            cpool_in: None,
            boolean: boolean_context.as_mut(),
        },
    );
    if boolean_context.as_ref().is_some_and(|ctx| ctx.unsupported) {
        // Frame-loading guards and profile-specific
        // skipping instructions need their implicit
        // successors; keep the original reader (Java
        // comment).
        actions.clear();
        next_offsets.clear();
        visited.clear();
        entry = read_at_pos(
            ReadAtPosInputs {
                sis,
                version,
                ip_in: start_ip,
                start_ip,
                end_ip,
            },
            ReadAtPosOutputs {
                actions: &mut actions,
                next_offsets: &mut next_offsets,
                visited_containers: &mut visited,
                outer_queue: None,
                cpool_in: None,
                boolean: None,
            },
        );
    }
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
    if fire_action_list_parsed(&mut list, None) {
        let charset = list.charset.clone();
        let file_data = std::mem::take(&mut list.file_data);
        list = fix_action_list(
            list.actions,
            None::<&HashMap<i64, i64>>,
            &charset,
            version,
            file_data,
        );
    }
    if deobfuscation_mode == 1 {
        ActionDeobfuscator.action_list_parsed(&mut list);
    }
    list.deobfuscation_mode = deobfuscation_mode;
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
        let mut refs: Vec<&dyn Action> = list.actions.iter().map(AsRef::as_ref).collect();
        refs.push(&jump);
        let boxed_refs: Vec<ActionBox> = refs.iter().map(|a| (*a).clone_action()).collect();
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
        ReadAtPosInputs {
            sis,
            version,
            ip_in: start_ip,
            start_ip,
            end_ip: end_ip + 1,
        },
        ReadAtPosOutputs {
            actions: &mut actions,
            next_offsets: &mut next_offsets,
            visited_containers: &mut visited,
            outer_queue: None,
            cpool_in: None,
            boolean: None,
        },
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

/// Reads a jump-queue action list from raw bytes
/// with a deobfuscation mode (see
/// [`read_action_list_with_mode`]).
#[must_use]
pub fn read_action_list_from_bytes_with_mode(
    data: &[u8],
    version: i32,
    deobfuscation_mode: i32,
) -> ActionList {
    let mut sis = SwfInputStream::new(data);
    read_action_list_with_mode(&mut sis, version, 0, -1, deobfuscation_mode)
}
