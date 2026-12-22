// SPDX-License-Identifier: LGPL-3.0-or-later
//! SCC condensation + bottom-up bitset DP for the
//! transitive closure (split of
//! `reachability_closure.rs`).

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph::reachability_cache::{ClosureData, PartBitSet};
use crate::graph::graph_part::GraphPartRef;

/// Identity pointer of a part (Java identity semantics).
pub(crate) fn part_ptr(part: &GraphPartRef) -> usize {
    Rc::as_ptr(part).cast::<u8>() as usize
}

/// Kosaraju SCC condensation + bottom-up bitset DP:
/// per-node reachable sets for the collected region in
/// region-local bit slots (`slots` maps global part
/// indices to slots and grows as external terminals'
/// sets are translated in), plus the set of nodes whose
/// reachable set is partial (the region was truncated at
/// `frontier` terminals, or a component depends on a
/// frontier/incomplete terminal; their clear bits are
/// unknown, not false). Returns the DP operation count
/// (union word rows + translated external bits) for
/// budget accounting.
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "SCC + DP kept whole (mirrors the walk's closure math)"
)]
pub(crate) fn closure_sets(
    direct: &[PartBitSet],
    adjacency: &[Vec<usize>],
    external: &[Vec<usize>],
    frontier: &[Vec<usize>],
    existing: &[ClosureData],
    slots: &mut (HashMap<usize, usize, FastBuildHasher>, Vec<usize>),
    nodes: &[GraphPartRef],
) -> (
    HashMap<usize, PartBitSet, FastBuildHasher>,
    std::collections::HashSet<usize, FastBuildHasher>,
    u64,
) {
    let count = nodes.len();
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (from, successors) in adjacency.iter().enumerate() {
        for &to in successors {
            reverse[to].push(from);
        }
    }
    // First pass: finishing order (iterative DFS).
    let mut visited = vec![false; count];
    let mut finishing: Vec<usize> = Vec::with_capacity(count);
    for start in 0..count {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        while let Some(frame) = stack.last_mut() {
            let (node, child) = *frame;
            if child < adjacency[node].len() {
                let next = adjacency[node][child];
                frame.1 += 1;
                if !visited[next] {
                    visited[next] = true;
                    stack.push((next, 0));
                }
            } else {
                finishing.push(node);
                stack.pop();
            }
        }
    }
    // Second pass: components on the reversed graph.
    let mut component_of = vec![usize::MAX; count];
    let mut components: Vec<Vec<usize>> = Vec::new();
    for &start in finishing.iter().rev() {
        if component_of[start] != usize::MAX {
            continue;
        }
        let component_index = components.len();
        let mut members: Vec<usize> = Vec::new();
        let mut stack: Vec<usize> = vec![start];
        component_of[start] = component_index;
        while let Some(node) = stack.pop() {
            members.push(node);
            for &predecessor in &reverse[node] {
                if component_of[predecessor] == usize::MAX {
                    component_of[predecessor] = component_index;
                    stack.push(predecessor);
                }
            }
        }
        components.push(members);
    }
    // Condensation DAG successor components (deduplicated).
    let mut comp_adjacency: Vec<Vec<usize>> = vec![Vec::new(); components.len()];
    for (from, successors) in adjacency.iter().enumerate() {
        let from_comp = component_of[from];
        for &to in successors {
            let to_comp = component_of[to];
            if to_comp != from_comp && !comp_adjacency[from_comp].contains(&to_comp) {
                comp_adjacency[from_comp].push(to_comp);
            }
        }
    }
    // Postorder over the DAG, then bottom-up unions.
    let mut comp_reach: Vec<PartBitSet> = vec![PartBitSet::new(); components.len()];
    let mut comp_complete: Vec<bool> = vec![true; components.len()];
    let mut ops: u64 = 0;
    let mut state = vec![0u8; components.len()];
    for start in 0..components.len() {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(frame) = stack.last_mut() {
            let (component, child) = *frame;
            if child < comp_adjacency[component].len() {
                let next = comp_adjacency[component][child];
                frame.1 += 1;
                if state[next] == 0 {
                    state[next] = 1;
                    stack.push((next, 0));
                }
            } else {
                let mut bits = PartBitSet::new();
                let mut complete = true;
                for &member in &components[component] {
                    // Direct sets are sparse (one bit per
                    // successor edge): set bits directly
                    // instead of unioning full-width rows.
                    for slot in direct[member].iter_set_bits() {
                        bits.set(slot);
                        ops += 1;
                    }
                    if !frontier[member].is_empty() {
                        complete = false;
                    }
                    for eff_ptr in &external[member] {
                        // Prefer a complete layer holding
                        // the terminal; fall back to any.
                        let known = existing
                            .iter()
                            .find(|layer| {
                                layer.by_node.contains_key(eff_ptr)
                                    && !layer.incomplete.contains(eff_ptr)
                            })
                            .or_else(|| {
                                existing
                                    .iter()
                                    .find(|layer| layer.by_node.contains_key(eff_ptr))
                            });
                        if let Some(known) = known {
                            if let Some(known_bits) = known.by_node.get(eff_ptr) {
                                // Translate the terminal's
                                // set from its slot space
                                // into this build's slots.
                                // Charged per source word
                                // iterated (word-equivalent
                                // with the union rows below).
                                ops += u64::try_from(known_bits.word_count()).unwrap_or(u64::MAX);
                                for slot in known_bits.iter_set_bits() {
                                    let global = known.local_to_global[slot];
                                    let local = assign_slot(&mut slots.0, &mut slots.1, global);
                                    bits.set(local);
                                }
                            }
                            if known.incomplete.contains(eff_ptr) {
                                complete = false;
                            }
                        }
                    }
                }
                for &successor in &comp_adjacency[component] {
                    ops += u64::try_from(comp_reach[successor].word_count()).unwrap_or(u64::MAX);
                    bits.or_with(&comp_reach[successor]);
                    if !comp_complete[successor] {
                        complete = false;
                    }
                }
                comp_reach[component] = bits;
                comp_complete[component] = complete;
                state[component] = 2;
                stack.pop();
            }
        }
    }
    let mut by_node: HashMap<usize, PartBitSet, FastBuildHasher> = fast_hash_map();
    let mut incomplete: std::collections::HashSet<usize, FastBuildHasher> = fast_hash_set();
    for (index, node) in nodes.iter().enumerate() {
        let ptr = part_ptr(node);
        by_node.insert(ptr, comp_reach[component_of[index]].clone());
        if !comp_complete[component_of[index]] {
            incomplete.insert(ptr);
        }
    }
    (by_node, incomplete, ops)
}

/// Local slot for a global part index, assigning the
/// next slot on first sight.
pub(crate) fn assign_slot(
    global_to_local: &mut HashMap<usize, usize, FastBuildHasher>,
    local_to_global: &mut Vec<usize>,
    global: usize,
) -> usize {
    if let Some(&slot) = global_to_local.get(&global) {
        return slot;
    }
    let slot = local_to_global.len();
    global_to_local.insert(global, slot);
    local_to_global.push(global);
    slot
}
