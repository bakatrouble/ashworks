// SPDX-License-Identifier: LGPL-3.0-or-later
//! Randomized postdominator oracle of the
//! `LoopDetectorPostDominatorTest` port (split of
//! `loop_detector_test.rs` at the oracle seam for the <400-line
//! layout limit): replicates `java.util.Random(2750)` and the
//! reference ordered-set algorithm from the Java test.

use ffdec_lib::graph::loop_detector::postdominator::FindNearestCommonPostDominatorInputs;
use std::collections::{HashMap, VecDeque};

use ffdec_lib::graph::basic_prev_next_walker::BasicPrevNextWalker;
use ffdec_lib::graph::graph_part::{GraphPart, GraphPartRef, part_eq, part_key};
use ffdec_lib::graph::graph_part_edge::GraphPartEdge;
use ffdec_lib::graph::loop_detector::{LoopDetector, contains_edge};
use ffdec_lib::graph::prev_next_walker::PrevNextWalker;
use std::collections::hash_map::Entry;

type Key = (i32, i32);

/// `java.util.Random` replica (48-bit LCG) for the randomized
/// postdominator oracle test.
struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    fn new(seed: u64) -> Self {
        Self {
            seed: (seed ^ 0x0005_DEEC_E66D) & ((1u64 << 48) - 1),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "deliberate java.util.Random 48-bit seed replication"
    )]
    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(0x0005_DEEC_E66D).wrapping_add(0xB);
        self.seed &= (1u64 << 48) - 1;
        (self.seed >> (48 - bits)) as i32
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "deliberate java.util.Random nextInt replication"
    )]
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound.isolate_lowest_one() == bound {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits - value + (bound - 1) >= 0 {
                return value;
            }
        }
    }

    fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "ported Java randomized test loop, single fixture builder"
)]
fn against_ordered_set_algorithm() {
    let walker = BasicPrevNextWalker;
    let detector = LoopDetector::new();
    let mut random = JavaRandom::new(2750);
    for run in 0..1000 {
        let count = if run % 20 == 0 {
            65 + random.next_int(80)
        } else {
            2 + random.next_int(20)
        };
        let mut parts: Vec<GraphPartRef> = Vec::new();
        for i in 0..count {
            let part = GraphPart::new(i, i);
            part.borrow_mut().closed_time = random.next_int(3);
            parts.push(part);
        }
        let mut back_edges: Vec<GraphPartEdge> = Vec::new();
        let mut ignored_edges: Vec<GraphPartEdge> = Vec::new();
        for part in &parts {
            for next in &parts.clone() {
                if random.next_int(6) == 0 {
                    part.borrow_mut().next_parts.push(next.clone());
                    next.borrow_mut().refs.push(part.clone());
                    if random.next_int(10) == 0 {
                        push_edge_unique(
                            &mut back_edges,
                            GraphPartEdge::new(part.clone(), next.clone()),
                        );
                    }
                    if random.next_int(10) == 0 {
                        push_edge_unique(
                            &mut ignored_edges,
                            GraphPartEdge::new(part.clone(), next.clone()),
                        );
                    }
                }
            }
        }
        let mut starts: Vec<GraphPartRef> = Vec::new();
        let mut stops: Vec<GraphPartRef> = Vec::new();
        let mut excluded: Vec<GraphPartRef> = Vec::new();
        let mut direct: Vec<GraphPartRef> = Vec::new();
        for part in &parts {
            if random.next_boolean() {
                starts.push(part.clone());
            }
            if random.next_int(5) == 0 {
                stops.push(part.clone());
            }
            if random.next_int(5) == 0 {
                excluded.push(part.clone());
            }
            if random.next_boolean() {
                direct.push(part.clone());
            }
        }
        let expected = reference_post_dominator(
            &starts,
            &back_edges,
            &stops,
            &walker,
            &ignored_edges,
            &excluded,
            &direct,
        );
        let actual =
            detector.find_nearest_common_post_dominator(&FindNearestCommonPostDominatorInputs {
                start_parts: &starts,
                back_edges: &back_edges,
                stop_parts: &stops,
                pnw: &walker,
                ignored_edges: &ignored_edges,
                excluded_candidates: &excluded,
                direct_out_parts: &direct,
            });
        assert!(
            match (&expected, &actual) {
                (Some(e), Some(a)) => std::rc::Rc::ptr_eq(e, a),
                (None, None) => true,
                _ => false,
            },
            "run {run}: expected {expected:?}, got {actual:?}"
        );
    }
}

fn push_edge_unique(edges: &mut Vec<GraphPartEdge>, edge: GraphPartEdge) {
    if !edges.iter().any(|existing| existing.edge_eq(&edge)) {
        edges.push(edge);
    }
}

/// Reference ordered-set postdominator (Java test oracle, ported).
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "ported Java test oracle kept whole for test-for-test fidelity"
)]
fn reference_post_dominator(
    start_parts: &[GraphPartRef],
    back_edges: &[GraphPartEdge],
    stop_parts: &[GraphPartRef],
    pnw: &dyn PrevNextWalker,
    ignored_edges: &[GraphPartEdge],
    excluded_candidates: &[GraphPartRef],
    direct_out_parts: &[GraphPartRef],
) -> Option<GraphPartRef> {
    if start_parts.is_empty() {
        return None;
    }
    let mut successors: Vec<(GraphPartRef, Vec<GraphPartRef>)> = Vec::new();
    let mut queue: VecDeque<GraphPartRef> = start_parts.iter().cloned().collect();
    while let Some(part) = queue.pop_front() {
        if successors.iter().any(|(known, _)| part_eq(known, &part)) {
            continue;
        }
        let mut next_parts: Vec<GraphPartRef> = Vec::new();
        successors.push((part.clone(), Vec::new()));
        if stop_parts.iter().any(|stop| part_eq(stop, &part)) {
            continue;
        }
        for next in pnw.get_next(&part) {
            let edge = GraphPartEdge::new(part.clone(), next.clone());
            if contains_edge(ignored_edges, &edge) || contains_edge(back_edges, &edge) {
                continue;
            }
            next_parts.push(next.clone());
            queue.push_back(next);
        }
        let last = successors.len() - 1;
        successors[last].1 = next_parts;
    }

    let all_parts: Vec<GraphPartRef> = successors.iter().map(|(part, _)| part.clone()).collect();
    let mut post_dominators: HashMap<Key, Vec<GraphPartRef>> = HashMap::new();
    for (part, nexts) in &successors {
        let initial = if nexts.is_empty() {
            vec![part.clone()]
        } else {
            all_parts.clone()
        };
        post_dominators.insert(part_key(part), initial);
    }

    loop {
        let mut changed = false;
        for (part, nexts) in successors.clone() {
            let mut updated: Vec<GraphPartRef> = vec![part.clone()];
            if !nexts.is_empty() {
                let mut common = post_dominators[&part_key(&nexts[0])].clone();
                for next in &nexts[1..] {
                    let next_set = &post_dominators[&part_key(next)];
                    common.retain(|candidate| next_set.iter().any(|c| part_eq(c, candidate)));
                }
                for candidate in common {
                    if !updated.iter().any(|existing| part_eq(existing, &candidate)) {
                        updated.push(candidate);
                    }
                }
            }
            let current = &post_dominators[&part_key(&part)];
            let same = current.len() == updated.len()
                && current
                    .iter()
                    .all(|candidate| updated.iter().any(|u| part_eq(u, candidate)));
            if !same {
                post_dominators.insert(part_key(&part), updated);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut common_post_dominators: Option<Vec<GraphPartRef>> = None;
    for start_part in start_parts {
        let part_post_dominators = post_dominators.get(&part_key(start_part))?;
        match &mut common_post_dominators {
            None => common_post_dominators = Some(part_post_dominators.clone()),
            Some(common) => {
                common
                    .retain(|candidate| part_post_dominators.iter().any(|c| part_eq(c, candidate)));
            }
        }
    }
    let mut common_post_dominators = common_post_dominators?;
    common_post_dominators.retain(|candidate| {
        !excluded_candidates
            .iter()
            .any(|excluded| part_eq(excluded, candidate))
    });
    if common_post_dominators.is_empty() {
        return None;
    }

    let successor_map: HashMap<Key, Vec<GraphPartRef>> = successors
        .iter()
        .map(|(part, nexts)| (part_key(part), nexts.clone()))
        .collect();
    let mut distance_sums: HashMap<Key, i64> = common_post_dominators
        .iter()
        .map(|part| (part_key(part), 0i64))
        .collect();
    for start_part in start_parts {
        let mut distances: HashMap<Key, i64> = HashMap::new();
        let mut distance_queue: VecDeque<GraphPartRef> = VecDeque::new();
        distances.insert(part_key(start_part), 0);
        distance_queue.push_back(start_part.clone());
        while let Some(part) = distance_queue.pop_front() {
            let next_distance = distances[&part_key(&part)] + 1;
            for next in successor_map
                .get(&part_key(&part))
                .cloned()
                .unwrap_or_default()
            {
                if let Entry::Vacant(e) = distances.entry(part_key(&next)) {
                    e.insert(next_distance);
                    distance_queue.push_back(next);
                }
            }
        }
        for candidate in &common_post_dominators {
            let distance = distances.get(&part_key(candidate)).copied()?;
            // Candidate keys were inserted into the sums map
            // above, so the entry always exists.
            if let Some(sum) = distance_sums.get_mut(&part_key(candidate)) {
                *sum += distance;
            }
        }
    }

    let mut result: Option<GraphPartRef> = None;
    for candidate in &common_post_dominators {
        let Some(current) = result.clone() else {
            result = Some(candidate.clone());
            continue;
        };
        let candidate_sum = distance_sums[&part_key(candidate)];
        let result_sum = distance_sums[&part_key(&current)];
        let cand_direct = direct_out_parts.iter().any(|p| part_eq(p, candidate));
        let res_direct = direct_out_parts.iter().any(|p| part_eq(p, &current));
        if candidate_sum < result_sum
            || (candidate_sum == result_sum && cand_direct && !res_direct)
            || (candidate_sum == result_sum
                && cand_direct == res_direct
                && candidate.borrow().closed_time < current.borrow().closed_time)
        {
            result = Some(candidate.clone());
        }
    }
    result
}
