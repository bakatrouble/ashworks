// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jump-separated (shuffled) register
//! prologue/epilogue variant of
//! `ActionDefineFunctionPushRegistersCleaner`
//! (Java `cleanJumpSeparatedRegisters` +
//! `followJumps`): obfuscators shuffle the
//! register save/restore instructions and link
//! them with jumps; execution order is followed
//! while body/branches stay in place. The now
//! unreachable restore instructions are kept in
//! place (deleting scattered blocks could
//! redirect physical fallthrough).

use std::collections::HashSet;

use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::fix::store_size;
use crate::flash::action::reader::list::container_sizes;
use crate::flash::action::reader::mutate::{action_key, add_action, index_of_key};
use crate::flash::action::swf4::ActionPop;
use crate::flash::action::swf4::push::{ActionPush, PushValue};
use crate::flash::action::swf5::register::ActionReturn;
use crate::graph::graph_source_item::GraphSourceItem;

use super::ActionDefineFunctionPushRegistersCleaner;
use super::helpers::{is_action, push_with_values, return_like, store_register_number, usize_at};
use super::jump_follow::follow_jumps;
use super::jump_follow::{JumpScan, PrologueScan};
use crate::flash::action::swf5::register::ActionStoreRegister;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;

/// Accumulator sets of the entry scan.
#[derive(Default)]
struct JumpScanSets {
    entries: HashSet<i32>,
    void_entries: HashSet<i32>,
    cleanup: HashSet<i32>,
    exits: HashSet<i32>,
}

impl JumpScanSets {
    fn into_scan(self) -> JumpScan {
        JumpScan {
            entries: self.entries,
            void_entries: self.void_entries,
            cleanup: self.cleanup,
            exits: self.exits,
        }
    }
}

impl ActionDefineFunctionPushRegistersCleaner {
    /// Jump-separated shape (Java
    /// `cleanJumpSeparatedRegisters`; body range is
    /// `[start, end)`).
    pub(super) fn clean_jump_separated_registers(
        code: &mut ActionList,
        start: i32,
        end: i32,
    ) -> bool {
        let Some((registers, pushes, prologue)) = Self::phase_scan_prologue(code, start, end)
        else {
            return false;
        };
        let Some(scan) = Self::phase_scan_entries(code, start, end, &registers) else {
            return false;
        };
        if !Self::phase_check_exits(code, start, end, &registers, &prologue, &scan) {
            return false;
        }
        let JumpScan {
            entries,
            void_entries,
            ..
        } = scan;
        // Keep the now-unreachable restore
        // instructions in place (Java comment).
        Self::phase_apply_cleanup(code, &pushes, &entries, &void_entries)
    }

    fn phase_apply_cleanup(
        code: &mut ActionList,
        pushes: &FastHashMap<i32, i32>,
        entries: &HashSet<i32>,
        void_entries: &HashSet<i32>,
    ) -> bool {
        let mut saved_pushes: Vec<(usize, i32)> = Vec::new();
        for (index, prefix) in pushes {
            if let Some(pushed) = code.get(*index) {
                saved_pushes.push((action_key(pushed), *prefix));
            }
        }
        let mut entry_positions: Vec<i32> = entries.iter().copied().collect();
        entry_positions.sort_unstable_by(|a, b| b.cmp(a));
        for entry in entry_positions {
            let Some(original) = code.get(entry) else {
                return false;
            };
            let replacement = return_like(original);
            let charset = code.charset.clone();
            if void_entries.contains(&entry) {
                let mut undefined = push_with_values(vec![PushValue::Undefined], &charset);
                undefined.set_virtual_address(original.get_virtual_address());
                undefined.base.file_offset = original.get_file_offset();
                add_action(
                    &mut code.actions,
                    &charset,
                    usize_at(entry),
                    Box::new(undefined),
                    false,
                    true,
                );
                add_action(
                    &mut code.actions,
                    &charset,
                    usize_at(entry + 1),
                    Box::new(replacement),
                    false,
                    false,
                );
                code.remove_action(usize_at(entry + 2));
            } else {
                add_action(
                    &mut code.actions,
                    &charset,
                    usize_at(entry),
                    Box::new(replacement),
                    false,
                    true,
                );
                code.remove_action(usize_at(entry + 1));
            }
        }
        let mut push_positions: Vec<(i32, i32)> = saved_pushes
            .iter()
            .filter_map(|(key, prefix)| {
                let index = index_of_key(&code.actions, *key);
                if index >= 0 {
                    Some((index, *prefix))
                } else {
                    None
                }
            })
            .collect();
        push_positions.sort_unstable_by_key(|(index, _)| std::cmp::Reverse(*index));
        for (index, prefix) in push_positions {
            let Some(original_values) = code.get(index).and_then(super::push_values) else {
                continue;
            };
            let prefix_usize = usize::try_from(prefix).unwrap_or(0);
            let charset = code.charset.clone();
            if prefix_usize < original_values.len() {
                let Some(original) = code.get(index) else {
                    continue;
                };
                let constant_pool = original
                    .as_any()
                    .downcast_ref::<ActionPush>()
                    .and_then(|push| push.constant_pool.clone());
                let mut replacement =
                    push_with_values(original_values[prefix_usize..].to_vec(), &charset);
                replacement.constant_pool = constant_pool;
                replacement.set_virtual_address(original.get_virtual_address());
                replacement.base.file_offset = original.get_file_offset();
                add_action(
                    &mut code.actions,
                    &charset,
                    usize_at(index),
                    Box::new(replacement),
                    false,
                    true,
                );
                code.remove_action(usize_at(index + 1));
            } else {
                code.remove_action(usize_at(index));
            }
        }
        true
    }

    fn phase_scan_prologue(code: &mut ActionList, start: i32, end: i32) -> Option<PrologueScan> {
        if start >= end {
            return None;
        }
        let mut registers: Vec<i32> = Vec::new();
        let mut pushes: FastHashMap<i32, i32> = fast_hash_map();
        let mut prologue: HashSet<i32> = HashSet::new();
        let mut pos = follow_jumps(code, start, start, end, &mut prologue, false);
        while pos >= 0
            && let Some(action) = code.get(pos)
            && let Some(push) = action.as_any().downcast_ref::<ActionPush>()
        {
            let values = push.values.clone();
            let mut prefix = 0i32;
            for value in values.iter() {
                let PushValue::Register(register) = value else {
                    break;
                };
                if registers.contains(&register.number) {
                    return None;
                }
                registers.push(register.number);
                prefix += 1;
            }
            if prefix == 0 {
                break;
            }
            pushes.insert(pos, prefix);
            prologue.insert(pos);
            if prefix < i32::try_from(values.len()).unwrap_or(i32::MAX) {
                break;
            }
            pos = follow_jumps(code, pos + 1, start, end, &mut prologue, false);
        }
        if registers.is_empty() || pos < 0 {
            return None;
        }
        Some((registers, pushes, prologue))
    }

    fn phase_scan_entries(
        code: &mut ActionList,
        start: i32,
        end: i32,
        registers: &[i32],
    ) -> Option<JumpScan> {
        let mut sets = JumpScanSets::default();
        let mut i = start;
        while i < end {
            let action = code.get(i)?;
            // Containers and frame-loading guards
            // have their own control flow; do not
            // infer exits from the flat graph.
            if container_sizes(action).is_some() || store_size(action).is_some() {
                return None;
            }
            if !is_action::<ActionStoreRegister>(Some(action)) {
                i += 1;
                continue;
            }
            let Some(result_register) = store_register_number(action) else {
                i += 1;
                continue;
            };
            // Void functions restore the registers
            // and fall through `end` without a
            // result or Return.
            if registers.last() == Some(&result_register) {
                scan_void_store(code, start, end, registers, i, &mut sets);
            }
            if registers.contains(&result_register) {
                i += 1;
                continue;
            }
            scan_result_store(code, start, end, registers, result_register, i, &mut sets);
            i += 1;
        }
        Some(sets.into_scan())
    }
}

/// Void-store path of the entry scan: walks the
/// register-restore pops back to `end`.
fn scan_void_store(
    code: &ActionList,
    start: i32,
    end: i32,
    registers: &[i32],
    i: i32,
    sets: &mut JumpScanSets,
) {
    let mut path: HashSet<i32> = HashSet::new();
    let mut next = i;
    let mut last_pop = -1;
    for r in (0..registers.len()).rev() {
        let reg_matches = next >= start
            && next < end
            && code.get(next).and_then(store_register_number) == Some(registers[r]);
        if !reg_matches {
            next = -1;
            break;
        }
        path.insert(next);
        next = follow_jumps(code, next + 1, start, end, &mut path, false);
        if next < 0 || !is_action::<ActionPop>(code.get(next)) {
            next = -1;
            break;
        }
        path.insert(next);
        last_pop = next;
        next = follow_jumps(code, next + 1, start, end, &mut path, true);
    }
    if next == end {
        sets.entries.insert(i);
        sets.void_entries.insert(i);
        sets.exits.insert(last_pop);
        sets.cleanup.extend(path.iter().copied());
    }
}

/// Result-store path of the entry scan: walks the
/// restore pops to the single-result push and its
/// return.
fn scan_result_store(
    code: &ActionList,
    start: i32,
    end: i32,
    registers: &[i32],
    result_register: i32,
    i: i32,
    sets: &mut JumpScanSets,
) {
    let mut path: HashSet<i32> = HashSet::new();
    path.insert(i);
    let mut next = follow_jumps(code, i + 1, start, end, &mut path, false);
    if next >= 0 && is_action::<ActionPop>(code.get(next)) {
        path.insert(next);
        next = scan_register_restore(code, start, end, registers, next, &mut path);
        if next >= 0 {
            next = follow_jumps(code, next + 1, start, end, &mut path, false);
        }
        if result_push_registers(code, next, result_register) {
            path.insert(next);
            next = follow_jumps(code, next + 1, start, end, &mut path, false);
            if next >= 0 && is_action::<ActionReturn>(code.get(next)) {
                path.insert(next);
                sets.entries.insert(i);
                sets.exits.insert(next);
                sets.cleanup.extend(path.iter().copied());
            }
        }
    }
}

/// Register-restore walk of [`scan_result_store`]:
/// pops and re-stores for every saved register.
fn scan_register_restore(
    code: &ActionList,
    start: i32,
    end: i32,
    registers: &[i32],
    mut next: i32,
    path: &mut HashSet<i32>,
) -> i32 {
    for r in (0..registers.len()).rev() {
        if next < 0 {
            break;
        }
        next = follow_jumps(code, next + 1, start, end, path, false);
        if next < 0 || code.get(next).and_then(store_register_number) != Some(registers[r]) {
            next = -1;
            break;
        }
        path.insert(next);
        next = follow_jumps(code, next + 1, start, end, path, false);
        if next < 0 || !is_action::<ActionPop>(code.get(next)) {
            next = -1;
            break;
        }
        path.insert(next);
    }
    next
}

/// Whether `code[next]` is the single-result push
/// of `result_register`.
fn result_push_registers(code: &ActionList, next: i32, result_register: i32) -> bool {
    if next < 0 {
        return false;
    }
    let Some(result_push) = code
        .get(next)
        .and_then(|a| a.as_any().downcast_ref::<ActionPush>())
    else {
        return false;
    };
    result_push.values.len() == 1
        && matches!(
            &result_push.values[0],
            PushValue::Register(rn) if rn.number == result_register
        )
}
