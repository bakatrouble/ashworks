// SPDX-License-Identifier: LGPL-3.0-or-later
//! Local register usage walk split of `AVM2Graph`:
//! `walkLocalRegsUsage` + `calculateLocalRegsUsage`.
//! The Java `reverseFinallyJumps` map computed in
//! `calculateLocalRegsUsage` is unused upstream and
//! not ported. The `ignoredSwitches` parameter of
//! the Java method is likewise unused (the walk
//! reads `localData.ignoredSwitches`) and kept for
//! signature parity.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::throw_state::ThrowState;

use super::finally_switch_helpers::{
    get_local_register_id, is_get_local_ins, is_opcode, is_set_local_ins, set_local_register_id,
};
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::graph::make_graph::search_part;
use crate::graph::graph_part;

/// Arguments for [`walk_local_regs_usage`].
pub(super) struct WalkLocalRegsUsageArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub code: &'a1 [Avm2Instruction],
    pub throw_states: &'a2 [ThrowState],
    pub local_data: &'a3 Avm2LocalData,
    pub get_local_pos: &'a4 mut HashSet<i32>,
    pub start_part: &'a5 GraphPartRef,
    pub part: &'a6 GraphPartRef,
    pub visited: &'a7 mut Vec<GraphPartRef>,
    pub ip: i32,
    pub search_reg_id: i32,
}

/// Walks register usages from a part (Java
/// `walkLocalRegsUsage`).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn walk_local_regs_usage(args: WalkLocalRegsUsageArgs<'_, '_, '_, '_, '_, '_, '_>) {
    let WalkLocalRegsUsageArgs {
        code,
        throw_states,
        local_data,
        get_local_pos,
        start_part,
        part,
        visited,
        ip,
        search_reg_id,
    } = args;
    let mut queue: VecDeque<(GraphPartRef, i32)> = VecDeque::new();
    queue.push_back((part.clone(), ip));

    // Java `visited` is a Set<GraphPart> and the local-data
    // part maps are hash-backed; key mirrors keep membership
    // O(1) per node instead of linear scans over visited and
    // every map value. The maps are immutable for
    // the walk's duration.
    let mut visited_keys: HashSet<(i32, i32)> = visited.iter().map(graph_part::part_key).collect();
    let finally_keys: HashSet<(i32, i32)> = local_data
        .finally_throw_parts
        .values()
        .map(graph_part::part_key)
        .collect();
    let ignored_keys: HashSet<(i32, i32)> = local_data
        .ignored_switches
        .values()
        .map(graph_part::part_key)
        .collect();
    let default_keys: HashSet<(i32, i32)> = local_data
        .default_parts
        .values()
        .map(graph_part::part_key)
        .collect();
    let mut throw_targets: HashMap<(i32, i32), Vec<GraphPartRef>> = HashMap::new();
    for throw_state in throw_states {
        if let Some(target) = &throw_state.target_part {
            for throwing in &throw_state.throwing_parts {
                throw_targets
                    .entry(graph_part::part_key(throwing))
                    .or_default()
                    .push(target.clone());
            }
        }
    }

    'loopq: while let Some((window_part, window_ip)) = queue.pop_front() {
        let part = window_part;
        let ip = window_ip;
        let part_key = graph_part::part_key(&part);

        if visited_keys.contains(&part_key) && !part_eq(&part, start_part) {
            continue;
        }
        if finally_keys.contains(&part_key) {
            visited_keys.insert(part_key);
            visited.push(part.clone());
            continue;
        }

        let end = part.borrow().end;
        for i in ip..=end {
            let Some(ins) = code.get(usize::try_from(i).unwrap_or(0)) else {
                continue;
            };
            if is_set_local_ins(ins) && set_local_register_id(ins) == Some(search_reg_id) {
                continue 'loopq;
            }
            if is_get_local_ins(ins) && get_local_register_id(ins) == Some(search_reg_id) {
                get_local_pos.insert(i);
            }
            let code_op = ins.definition.code;
            if [
                avm2_instructions::IncLocal,
                avm2_instructions::IncLocalI,
                avm2_instructions::IncLocalP,
                avm2_instructions::DecLocal,
                avm2_instructions::DecLocalI,
                avm2_instructions::DecLocalP,
            ]
            .contains(&code_op)
                && ins.operands.first() == Some(&search_reg_id)
            {
                get_local_pos.insert(i);
            }
            if (is_opcode(ins, avm2_instructions::IncLocalP)
                || is_opcode(ins, avm2_instructions::DecLocalP))
                && ins.operands.get(1) == Some(&search_reg_id)
            {
                get_local_pos.insert(i);
            }
            if is_opcode(ins, avm2_instructions::HasNext2) {
                if ins.operands.first() == Some(&search_reg_id) {
                    get_local_pos.insert(i);
                }
                if ins.operands.get(1) == Some(&search_reg_id) {
                    get_local_pos.insert(i);
                }
            }
        }

        if visited_keys.contains(&part_key) {
            continue;
        }
        visited_keys.insert(part_key);
        visited.push(part.clone());

        // Java try/finally: the finally enqueue runs
        // on every path through the try block.
        let mut enqueue_next_parts = true;
        if ignored_keys.contains(&part_key) {
            // stop on switch (Java `return` in try)
            enqueue_next_parts = false;
        } else if let Some(target_part) = local_data.finally_jump_target(&part) {
            if default_keys.contains(&graph_part::part_key(&target_part)) {
                // okay, proceed to finally block:
                // fall through to nextParts enqueue
            } else if target_part.borrow().next_parts.len() == 1 {
                let next = target_part.borrow().next_parts[0].clone();
                queue.push_back((next, ip));
                enqueue_next_parts = false;
            } else {
                enqueue_next_parts = false;
            }
        }
        if enqueue_next_parts {
            for next in part.borrow().next_parts.clone() {
                let next_start = next.borrow().start;
                queue.push_back((next, next_start));
            }
        }
        if let Some(targets) = throw_targets.get(&part_key) {
            for target in targets {
                let target_start = target.borrow().start;
                queue.push_back((target.clone(), target_start));
            }
        }
    }
}

/// Calculates setlocal-to-getlocal usages (Java
/// `calculateLocalRegsUsage`).
#[must_use]
pub(super) fn calculate_local_regs_usage(
    graph: &GraphContext,
    code: &[Avm2Instruction],
    throw_states: &[ThrowState],
    local_data: &Avm2LocalData,
    _ignored_switches: &HashSet<i32>,
    all_parts: &[GraphPartRef],
) -> BTreeMap<i32, BTreeSet<i32>> {
    let mut set_local_pos_to_get_local_pos: BTreeMap<i32, BTreeSet<i32>> = BTreeMap::new();
    let mut set_local_pos_to_register_id: FastHashMap<i32, i32> = fast_hash_map();

    for part in all_parts {
        let (start, end) = {
            let borrowed = part.borrow();
            (borrowed.start, borrowed.end)
        };
        if start < 0 {
            continue;
        }
        for ip in start..=end {
            let Some(ins) = code.get(usize::try_from(ip).unwrap_or(usize::MAX)) else {
                continue;
            };
            if ip < 0 || usize::try_from(ip).unwrap_or(usize::MAX) >= code.len() {
                continue;
            }
            if is_set_local_ins(ins) {
                set_local_pos_to_get_local_pos.insert(ip, BTreeSet::new());
                if let Some(reg_id) = set_local_register_id(ins) {
                    set_local_pos_to_register_id.insert(ip, reg_id);
                }
            }
        }
    }

    let set_local_ips: Vec<i32> = set_local_pos_to_get_local_pos.keys().copied().collect();
    for ip in set_local_ips {
        let Some(part) = search_part(graph, ip + 1, all_parts) else {
            // might be last part of script
            continue;
        };
        let Some(search_reg_id) = set_local_pos_to_register_id.get(&ip).copied() else {
            continue;
        };
        let mut usages: HashSet<i32> = HashSet::new();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        walk_local_regs_usage(WalkLocalRegsUsageArgs {
            code,
            throw_states,
            local_data,
            get_local_pos: &mut usages,
            start_part: &part,
            part: &part,
            visited: &mut visited,
            ip: ip + 1,
            search_reg_id,
        });
        if let Some(entry) = set_local_pos_to_get_local_pos.get_mut(&ip) {
            entry.extend(usages);
        }
    }
    set_local_pos_to_get_local_pos
}
