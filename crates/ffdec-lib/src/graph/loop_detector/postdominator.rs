// SPDX-License-Identifier: LGPL-3.0-or-later
//! Nearest common postdominator of `LoopDetector` (split of
//! `LoopDetector.java` at the postdominator seam): successor
//! graph construction, iterative bitset fixed point with Java's
//! candidate ordering, and nearest selection by summed BFS
//! distance with direct-out / closed-time tie-breaks.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::graph::fast_hasher::{FastBuildHasher, fast_hash_map};
use crate::graph::graph_part::{GraphPartRef, contains_part, part_key};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_detector::{LoopDetector, contains_edge, graph_part_set_contains};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::reachability::reachability_cache::GraphPartBitSet;
use std::collections::hash_map::Entry;

type Key = (i32, i32);
type Successors = Vec<(GraphPartRef, Vec<GraphPartRef>)>;

/// Arguments for [`find_nearest_common_post_dominator`].
pub struct FindNearestCommonPostDominatorInputs<'a> {
    pub start_parts: &'a [GraphPartRef],
    pub back_edges: &'a [GraphPartEdge],
    pub stop_parts: &'a [GraphPartRef],
    pub pnw: &'a dyn PrevNextWalker,
    pub ignored_edges: &'a [GraphPartEdge],
    pub excluded_candidates: &'a [GraphPartRef],
    pub direct_out_parts: &'a [GraphPartRef],
}

impl LoopDetector {
    /// Java `findNearestCommonPostDominator`.
    #[must_use]
    pub fn find_nearest_common_post_dominator(
        self,
        args: &FindNearestCommonPostDominatorInputs,
    ) -> Option<GraphPartRef> {
        let FindNearestCommonPostDominatorInputs {
            start_parts,
            back_edges,
            stop_parts,
            pnw,
            ignored_edges,
            excluded_candidates,
            direct_out_parts,
        } = *args;
        if start_parts.is_empty() {
            return None;
        }
        let successors =
            build_successor_graph(start_parts, stop_parts, pnw, back_edges, ignored_edges);
        let (post_dominators, post_dominator_order) = compute_post_dominators(&successors);
        select_nearest(
            &successors,
            &post_dominators,
            &post_dominator_order,
            start_parts,
            excluded_candidates,
            direct_out_parts,
        )
    }
}

/// Builds the reachable successor graph (Java first phase;
/// stop parts are included as sinks).
fn build_successor_graph(
    start_parts: &[GraphPartRef],
    stop_parts: &[GraphPartRef],
    pnw: &dyn PrevNextWalker,
    back_edges: &[GraphPartEdge],
    ignored_edges: &[GraphPartEdge],
) -> Successors {
    let mut successors: Successors = Vec::new();
    let mut queue: VecDeque<GraphPartRef> = start_parts.iter().cloned().collect();
    let mut queued: HashSet<Key, FastBuildHasher> = HashSet::default();
    // Key -> successors index (same first-seen order as the
    // vec); replaces the per-node linear scans.
    let mut successor_index: HashMap<Key, usize, FastBuildHasher> = fast_hash_map();
    while let Some(part) = queue.pop_front() {
        let key = part_key(&part);
        if successor_index.contains_key(&key) {
            continue;
        }
        let entry_index = successors.len();
        successor_index.insert(key, entry_index);
        let mut next_parts: Vec<GraphPartRef> = Vec::new();
        successors.push((part.clone(), Vec::new()));
        if contains_part(stop_parts, &part) {
            continue;
        }
        for next in pnw.get_next(&part) {
            let edge = GraphPartEdge::new(part.clone(), next.clone());
            if contains_edge(ignored_edges, &edge) || contains_edge(back_edges, &edge) {
                continue;
            }
            next_parts.push(next.clone());
            if queued.insert(part_key(&next)) {
                queue.push_back(next);
            }
        }
        successors[entry_index].1 = next_parts;
    }
    successors
}

/// Iterative postdominator fixed point with Java's candidate
/// ordering (Java second phase). Java uses `BitSet[]`
/// (LoopDetector.java:1063); SipHash sets per node were the
/// hot spot on large successor graphs.
fn compute_post_dominators(successors: &Successors) -> (Vec<GraphPartBitSet>, Vec<Vec<usize>>) {
    let parts_len = successors.len();
    let indices: HashMap<Key, usize, FastBuildHasher> = successors
        .iter()
        .enumerate()
        .map(|(index, (part, _))| (part_key(part), index))
        .collect();
    let all_indices: Vec<usize> = (0..parts_len).collect();
    let next_indices: Vec<Vec<usize>> = successors
        .iter()
        .map(|(_, nexts)| {
            nexts
                .iter()
                .filter_map(|next| indices.get(&part_key(next)).copied())
                .collect()
        })
        .collect();

    let mut post_dominators: Vec<GraphPartBitSet> = Vec::with_capacity(parts_len);
    let mut post_dominator_order: Vec<Vec<usize>> = Vec::with_capacity(parts_len);
    for (i, (_, nexts)) in successors.iter().enumerate() {
        if nexts.is_empty() {
            let mut only = GraphPartBitSet::new();
            only.set(i);
            post_dominators.push(only);
            post_dominator_order.push(vec![i]);
        } else {
            post_dominators.push(GraphPartBitSet::all_set(parts_len));
            post_dominator_order.push(all_indices.clone());
        }
    }

    // Version stamps skip nodes whose successors are
    // unchanged since their last computation: `updated`
    // is a pure function of the successor sets, so a
    // skip reproduces the Java sweep's no-change visit
    // exactly (same sets read, same update moments).
    let mut versions = vec![0u64; parts_len];
    let mut computed: Vec<Vec<u64>> = next_indices
        .iter()
        .map(|nexts| vec![u64::MAX; nexts.len()])
        .collect();

    loop {
        let mut changed = false;
        for i in 0..parts_len {
            let next = &next_indices[i];
            if next
                .iter()
                .zip(computed[i].iter())
                .all(|(succ, seen)| versions[*succ] == *seen)
            {
                continue;
            }
            computed[i] = next.iter().map(|succ| versions[*succ]).collect();
            let mut updated = GraphPartBitSet::new();
            if let Some(first) = next.first() {
                updated.clone_from(&post_dominators[*first]);
                for other in &next[1..] {
                    updated.and_with(&post_dominators[*other]);
                }
            }
            updated.set(i);
            if updated != post_dominators[i] {
                versions[i] += 1;
                let mut order = vec![i];
                if let Some(first) = next.first() {
                    for candidate in post_dominator_order[*first].clone() {
                        if candidate != i && updated.get(candidate) {
                            order.push(candidate);
                        }
                    }
                }
                post_dominator_order[i] = order;
                post_dominators[i] = updated;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (post_dominators, post_dominator_order)
}

/// Common-candidate intersection, distance sums, and nearest
/// selection (Java third phase).
fn select_nearest(
    successors: &Successors,
    post_dominators: &[GraphPartBitSet],
    post_dominator_order: &[Vec<usize>],
    start_parts: &[GraphPartRef],
    excluded_candidates: &[GraphPartRef],
    direct_out_parts: &[GraphPartRef],
) -> Option<GraphPartRef> {
    let parts: Vec<GraphPartRef> = successors.iter().map(|(part, _)| part.clone()).collect();
    let indices: HashMap<Key, usize, FastBuildHasher> = parts
        .iter()
        .enumerate()
        .map(|(index, part)| (part_key(part), index))
        .collect();

    let mut common: Option<GraphPartBitSet> = None;
    let mut common_order: Vec<usize> = Vec::new();
    for start_part in start_parts {
        let index = *indices.get(&part_key(start_part))?;
        match &mut common {
            None => {
                common = Some(post_dominators[index].clone());
                common_order.clone_from(&post_dominator_order[index]);
            }
            Some(common_set) => {
                common_set.and_with(&post_dominators[index]);
            }
        }
    }
    let common = common?;

    let common_candidates: Vec<GraphPartRef> = common_order
        .iter()
        .filter(|index| common.get(**index))
        .map(|index| parts[*index].clone())
        .filter(|part| !graph_part_set_contains(excluded_candidates, part))
        .collect();
    if common_candidates.is_empty() {
        return None;
    }

    let successor_map: HashMap<Key, Vec<GraphPartRef>, FastBuildHasher> = successors
        .iter()
        .map(|(part, nexts)| (part_key(part), nexts.clone()))
        .collect();
    let mut distance_sums: HashMap<Key, i64, FastBuildHasher> = common_candidates
        .iter()
        .map(|part| (part_key(part), 0i64))
        .collect();
    for start_part in start_parts {
        let mut distances: HashMap<Key, i64, FastBuildHasher> = fast_hash_map();
        let mut distance_queue: VecDeque<GraphPartRef> = VecDeque::new();
        distances.insert(part_key(start_part), 0);
        distance_queue.push_back(start_part.clone());
        while let Some(part) = distance_queue.pop_front() {
            let next_distance = distances[&part_key(&part)] + 1;
            if let Some(nexts) = successor_map.get(&part_key(&part)) {
                for next in nexts.clone() {
                    if let Entry::Vacant(e) = distances.entry(part_key(&next)) {
                        e.insert(next_distance);
                        distance_queue.push_back(next);
                    }
                }
            }
        }
        for candidate in &common_candidates {
            let distance = *distances.get(&part_key(candidate))?;
            // Candidate keys were inserted into the sums map
            // above, so the entry always exists.
            if let Some(sum) = distance_sums.get_mut(&part_key(candidate)) {
                *sum += distance;
            }
        }
    }

    let mut result: Option<GraphPartRef> = None;
    for candidate in &common_candidates {
        let Some(current) = result.clone() else {
            result = Some(candidate.clone());
            continue;
        };
        let candidate_sum = distance_sums[&part_key(candidate)];
        let result_sum = distance_sums[&part_key(&current)];
        let candidate_direct = graph_part_set_contains(direct_out_parts, candidate);
        let result_direct = graph_part_set_contains(direct_out_parts, &current);
        let better = candidate_sum < result_sum
            || (candidate_sum == result_sum && candidate_direct && !result_direct)
            || (candidate_sum == result_sum
                && candidate_direct == result_direct
                && candidate.borrow().closed_time < current.borrow().closed_time);
        if better {
            result = Some(candidate.clone());
        }
    }
    result
}
