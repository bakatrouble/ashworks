// SPDX-License-Identifier: LGPL-3.0-or-later
//! SCC condensation + bottom-up bitset DP for the
//! transitive closure (split of
//! `reachability_closure.rs`).

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::reachability::reachability_cache::{ClosureData, GraphPartBitSet};

/// Identity pointer of a part (Java identity semantics).
pub(crate) fn graph_part_ptr(part: &GraphPartRef) -> usize {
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
pub(crate) fn closure_sets(
    direct: &[GraphPartBitSet],
    adjacency: &[Vec<usize>],
    external: &[Vec<usize>],
    frontier: &[Vec<usize>],
    existing: &[ClosureData],
    slots: &mut (HashMap<usize, usize, FastBuildHasher>, Vec<usize>),
    nodes: &[GraphPartRef],
) -> (
    HashMap<usize, GraphPartBitSet, FastBuildHasher>,
    std::collections::HashSet<usize, FastBuildHasher>,
    u64,
) {
    let reverse = reverse_adjacency(adjacency);
    let finishing = finishing_order(adjacency);
    let (components, component_of) = scc_components(&reverse, &finishing);
    let comp_adjacency = condensation_adjacency(adjacency, &component_of, components.len());
    let (comp_reach, comp_complete, ops) = comp_reach_sets(
        direct,
        &comp_adjacency,
        &components,
        frontier,
        external,
        existing,
        slots,
    );
    let mut by_node: HashMap<usize, GraphPartBitSet, FastBuildHasher> = fast_hash_map();
    let mut incomplete: std::collections::HashSet<usize, FastBuildHasher> = fast_hash_set();
    for (index, node) in nodes.iter().enumerate() {
        let ptr = graph_part_ptr(node);
        by_node.insert(ptr, comp_reach[component_of[index]].clone());
        if !comp_complete[component_of[index]] {
            incomplete.insert(ptr);
        }
    }
    (by_node, incomplete, ops)
}

/// Reverse adjacency.
fn reverse_adjacency(adjacency: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let count = adjacency.len();
    let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (from, successors) in adjacency.iter().enumerate() {
        for &to in successors {
            reverse[to].push(from);
        }
    }
    reverse
}

/// Kosaraju first pass: finishing order.
fn finishing_order(adjacency: &[Vec<usize>]) -> Vec<usize> {
    let count = adjacency.len();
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
    finishing
}

/// Kosaraju second pass: components + member map.
fn scc_components(reverse: &[Vec<usize>], finishing: &[usize]) -> (Vec<Vec<usize>>, Vec<usize>) {
    let count = reverse.len();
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
    (components, component_of)
}

/// Condensation DAG successor components (deduplicated).
fn condensation_adjacency(
    adjacency: &[Vec<usize>],
    component_of: &[usize],
    comp_count: usize,
) -> Vec<Vec<usize>> {
    let mut comp_adjacency: Vec<Vec<usize>> = vec![Vec::new(); comp_count];
    for (from, successors) in adjacency.iter().enumerate() {
        let from_comp = component_of[from];
        for &to in successors {
            let to_comp = component_of[to];
            if to_comp != from_comp && !comp_adjacency[from_comp].contains(&to_comp) {
                comp_adjacency[from_comp].push(to_comp);
            }
        }
    }
    comp_adjacency
}

/// Bits/complete of one member node (direct bits plus
/// translated external terminals).
fn member_bits(
    member: usize,
    direct: &[GraphPartBitSet],
    frontier: &[Vec<usize>],
    external: &[Vec<usize>],
    existing: &[ClosureData],
    slots: &mut (HashMap<usize, usize, FastBuildHasher>, Vec<usize>),
    ops: &mut u64,
) -> (GraphPartBitSet, bool) {
    let mut bits = GraphPartBitSet::new();
    let mut complete = true;
    // Direct sets are sparse (one bit per
    // successor edge): set bits directly
    // instead of unioning full-width rows.
    for slot in direct[member].iter_set_bits() {
        bits.set(slot);
        *ops += 1;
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
                layer.by_node.contains_key(eff_ptr) && !layer.incomplete.contains(eff_ptr)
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
                *ops += u64::try_from(known_bits.word_count()).unwrap_or(u64::MAX);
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
    (bits, complete)
}

/// Bottom-up component reach DP (postorder unions).
fn comp_reach_sets(
    direct: &[GraphPartBitSet],
    comp_adjacency: &[Vec<usize>],
    components: &[Vec<usize>],
    frontier: &[Vec<usize>],
    external: &[Vec<usize>],
    existing: &[ClosureData],
    slots: &mut (HashMap<usize, usize, FastBuildHasher>, Vec<usize>),
) -> (Vec<GraphPartBitSet>, Vec<bool>, u64) {
    let mut comp_reach: Vec<GraphPartBitSet> = vec![GraphPartBitSet::new(); components.len()];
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
                let mut bits = GraphPartBitSet::new();
                let mut complete = true;
                for &member in &components[component] {
                    let (member_bits, member_complete) = member_bits(
                        member, direct, frontier, external, existing, slots, &mut ops,
                    );
                    bits.or_with(&member_bits);
                    if !member_complete {
                        complete = false;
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
    (comp_reach, comp_complete, ops)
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
