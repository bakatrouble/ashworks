// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jump-following helper of the push-registers
//! cleaner (split of `jump_separated.rs` for the
//! layout limit).

use std::collections::HashSet;

use crate::flash::action::action_list::ActionList;
use crate::flash::action::reader::mutate::get_index_by_address;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::graph::fast_hasher::FastHashMap;

use super::ActionDefineFunctionPushRegistersCleaner;

/// Follows unconditional jumps from `pos` (Java
/// `followJumps`); records visited positions in
/// `path`; `-1` on cycles/out-of-range (or `end`
/// when `allow_end` and the walk lands exactly on
/// `end`).
pub(super) fn follow_jumps(
    code: &ActionList,
    mut pos: i32,
    start: i32,
    end: i32,
    path: &mut HashSet<i32>,
    allow_end: bool,
) -> i32 {
    while pos >= start && pos < end {
        let Some(action) = code.get(pos) else {
            return -1;
        };
        let Some(jump) = action.as_any().downcast_ref::<ActionJump>() else {
            return if path.contains(&pos) { -1 } else { pos };
        };
        if !path.insert(pos) {
            return -1;
        }
        pos = get_index_by_address(&code.actions, jump.get_target_address());
    }
    if allow_end && pos == end { end } else { -1 }
}

pub(super) struct JumpScan {
    pub(super) entries: HashSet<i32>,
    pub(super) void_entries: HashSet<i32>,
    pub(super) cleanup: HashSet<i32>,
    pub(super) exits: HashSet<i32>,
}

/// Prologue scan results: saved registers, their
/// push prefixes, and prologue positions.
pub(super) type PrologueScan = (Vec<i32>, FastHashMap<i32, i32>, HashSet<i32>);

impl ActionDefineFunctionPushRegistersCleaner {
    pub(super) fn phase_check_exits(
        code: &mut ActionList,
        start: i32,
        end: i32,
        _registers: &[i32],
        prologue: &HashSet<i32>,
        scan: &JumpScan,
    ) -> bool {
        if scan.entries.is_empty() {
            return false;
        }
        // Every reachable exit must restore the
        // saved registers; branches into the middle
        // of either sequence are rejected.
        let mut visited: HashSet<i32> = HashSet::new();
        let mut pending: Vec<i32> = vec![start];
        while let Some(index) = pending.pop() {
            if index < start || index >= end {
                return false;
            }
            if !visited.insert(index) {
                continue;
            }
            let Some(action) = code.get(index) else {
                return false;
            };
            if action.is_exit() || scan.exits.contains(&index) {
                if !scan.exits.contains(&index) {
                    return false;
                }
                continue;
            }
            let mut targets: Vec<i32> = Vec::new();
            if let Some(jump) = action.as_any().downcast_ref::<ActionJump>() {
                targets.push(get_index_by_address(
                    &code.actions,
                    jump.get_target_address(),
                ));
            } else {
                targets.push(index + 1);
                if let Some(if_action) = action.as_any().downcast_ref::<ActionIf>() {
                    targets.push(get_index_by_address(
                        &code.actions,
                        if_action.get_target_address(),
                    ));
                } else if action.is_branch() || action.is_jump() {
                    return false;
                }
            }
            for target in targets {
                if (prologue.contains(&target) && !prologue.contains(&index))
                    || (scan.cleanup.contains(&target)
                        && !scan.entries.contains(&target)
                        && !scan.cleanup.contains(&index))
                {
                    return false;
                }
                pending.push(target);
            }
        }
        true
    }
}
