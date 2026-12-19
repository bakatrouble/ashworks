// SPDX-License-Identifier: LGPL-3.0-or-later
//! SCC condensation + bottom-up bitset DP for the
//! transitive closure (split of
//! `reachability_closure.rs`, FLEX-257).

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph::reachability_cache::PartBitSet;
use crate::graph::graph_part::GraphPartRef;

/// Identity pointer of a part (Java identity semantics).
pub(crate) fn part_ptr(part: &GraphPartRef) -> usize {
    Rc::as_ptr(part).cast::<u8>() as usize
}

/// Kosaraju SCC condensation + bottom-up bitset DP:
/// per-node reachable sets for the collected region.
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "SCC + DP kept whole (mirrors the walk's closure math)"
)]
pub(crate) fn closure_sets(
    direct: &[PartBitSet],
    adjacency: &[Vec<usize>],
    external: &[Vec<usize>],
    existing: Option<&HashMap<usize, PartBitSet, FastBuildHasher>>,
    nodes: &[GraphPartRef],
) -> HashMap<usize, PartBitSet, FastBuildHasher> {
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
                for &member in &components[component] {
                    bits.or_with(&direct[member]);
                    if let Some(known) = existing {
                        for eff_ptr in &external[member] {
                            if let Some(known_bits) = known.get(eff_ptr) {
                                bits.or_with(known_bits);
                            }
                        }
                    }
                }
                for &successor in &comp_adjacency[component] {
                    bits.or_with(&comp_reach[successor]);
                }
                comp_reach[component] = bits;
                state[component] = 2;
                stack.pop();
            }
        }
    }
    let mut by_node: HashMap<usize, PartBitSet, FastBuildHasher> =
        crate::graph::fast_hasher::fast_hash_map();
    for (index, node) in nodes.iter().enumerate() {
        by_node.insert(part_ptr(node), comp_reach[component_of[index]].clone());
    }
    by_node
}
