// SPDX-License-Identifier: LGPL-3.0-or-later
//! Abrupt-target reachability of `LoopDetector` (split of
//! `LoopDetector.java` at the `leadsOnlyToAbruptTargets` seam).

use std::collections::{HashMap, VecDeque};

use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq, part_key};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_detector::{LoopDetector, contains_edge};
use crate::graph::prev_next_walker::PrevNextWalker;

impl LoopDetector {
    /// Java `leadsOnlyToAbruptTargets`.
    pub(crate) fn leads_only_to_abrupt_targets(
        start_part: &GraphPartRef,
        boundary_targets: &[GraphPartRef],
        abrupt_targets: &[GraphPartRef],
        back_edges: &[GraphPartEdge],
        pnw: &dyn PrevNextWalker,
        ignored_edges: &[GraphPartEdge],
    ) -> bool {
        let mut successors: Vec<(GraphPartRef, Vec<GraphPartRef>)> = Vec::new();
        let mut queue: VecDeque<GraphPartRef> = VecDeque::new();
        queue.push_back(start_part.clone());
        let mut abrupt_target_found = false;

        while let Some(part) = queue.pop_front() {
            if successors.iter().any(|(known, _)| part_eq(known, &part)) {
                continue;
            }
            let mut next_parts: Vec<GraphPartRef> = Vec::new();
            successors.push((part.clone(), Vec::new()));
            let mut has_successor = false;
            for next in pnw.get_next(&part) {
                let edge = GraphPartEdge::new(part.clone(), next.clone());
                if contains_edge(ignored_edges, &edge) || contains_edge(back_edges, &edge) {
                    continue;
                }
                has_successor = true;
                if contains_part(boundary_targets, &next) {
                    if !contains_part(abrupt_targets, &next) {
                        return false;
                    }
                    abrupt_target_found = true;
                    continue;
                }
                next_parts.push(next.clone());
                queue.push_back(next);
            }
            if let Some(entry) = successors
                .iter_mut()
                .find(|(known, _)| part_eq(known, &part))
            {
                entry.1 = next_parts;
            }
            if !has_successor {
                return false;
            }
        }

        if !abrupt_target_found {
            return false;
        }

        topo_all_processed(&successors)
    }
}

/// Kahn topological check (Java `leadsOnlyToAbruptTargets`
/// second phase): every successor node is processed.
fn topo_all_processed(successors: &[(GraphPartRef, Vec<GraphPartRef>)]) -> bool {
    // Kahn topological check (Java second phase).
    let keys: Vec<GraphPartRef> = successors.iter().map(|(part, _)| part.clone()).collect();
    let mut incoming: HashMap<(i32, i32), i64> =
        keys.iter().map(|part| (part_key(part), 0)).collect();
    for (_, nexts) in successors {
        for next in nexts {
            if let Some(count) = incoming.get_mut(&part_key(next)) {
                *count += 1;
            }
        }
    }
    let mut zero_incoming: VecDeque<GraphPartRef> = keys
        .iter()
        .filter(|part| incoming.get(&part_key(part)).copied().unwrap_or(0) == 0)
        .cloned()
        .collect();
    let mut processed = 0usize;
    while let Some(part) = zero_incoming.pop_front() {
        processed += 1;
        if let Some((_, nexts)) = successors.iter().find(|(known, _)| part_eq(known, &part)) {
            for next in nexts.clone() {
                if let Some(count) = incoming.get_mut(&part_key(&next)) {
                    *count -= 1;
                    if *count == 0 {
                        zero_incoming.push_back(next);
                    }
                }
            }
        }
    }
    processed == successors.len()
}
