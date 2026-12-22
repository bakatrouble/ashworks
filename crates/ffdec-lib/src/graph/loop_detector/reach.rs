// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability / postdominator helpers of `LoopDetector` (split
//! of `LoopDetector.java`): natural-loop construction,
//! `getReachable`, condition completion, switch-fallthrough and
//! dead-end checks, abrupt-target reachability, and nearest
//! common postdominator computation.
//!
//! Sets are insertion-ordered `Vec<GraphPartRef>` with
//! `(start, end)` membership, except where Java uses identity
//! (`==`) — those sites use `Rc::ptr_eq` as noted.

use crate::graph::loop_detector::postdominator::FindNearestCommonPostDominatorArgs;
use std::collections::VecDeque;

use crate::graph::graph_part;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::PartKeySet;
use crate::graph::loop_detector::{LoopDetector, contains_edge, part_set_insert};
use crate::graph::prev_next_walker::PrevNextWalker;

/// Candidate break part with branch count (Java inner class
/// `CandidateResult`).
#[derive(Debug, Clone)]
pub struct CandidateResult {
    /// Part (Java `part`).
    pub part: GraphPartRef,
    /// Number of branches reaching it (Java `numBranches`).
    pub num_branches: i32,
    /// Whether in the direct out parts (Java `inOutParts`).
    pub in_out_parts: bool,
    /// Whether in parent breaks (Java `inBreaks`).
    pub in_breaks: bool,
}

impl std::fmt::Display for CandidateResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (numBranches: {}, closedTime: {}, inOutParts: {}, inBreaks: {})",
            self.part.borrow(),
            self.num_branches,
            self.part.borrow().closed_time,
            self.in_out_parts,
            self.in_breaks
        )
    }
}

/// Java `CandidateResult` comparator from `findBreaks`.
pub fn compare_candidates(
    a: &CandidateResult,
    b: &CandidateResult,
    _out_parts: &[GraphPartRef],
    _parent_breaks: &[GraphPartRef],
) -> std::cmp::Ordering {
    // Java precomputes `inOutParts`/`inBreaks` on the
    // candidate (its `outParts`/`parentBreaks` are Sets);
    // the ported fields carry the same memberships, so the
    // comparator is O(1) instead of rescanning per
    // comparison.
    if a.in_breaks != b.in_breaks {
        return if a.in_breaks {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Less
        };
    }
    let branches = b.num_branches.cmp(&a.num_branches);
    if branches != std::cmp::Ordering::Equal {
        return branches;
    }
    if a.in_out_parts != b.in_out_parts {
        return if a.in_out_parts {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        };
    }
    a.part
        .borrow()
        .closed_time
        .cmp(&b.part.borrow().closed_time)
}

/// Arguments for [`is_shared_pre_continue_join`].
pub(crate) struct IsSharedPreContinueJoinArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub target: &'a1 GraphPartRef,
    pub out_parts: &'a2 [GraphPartRef],
    pub abrupt_targets: &'a3 [GraphPartRef],
    pub exception_targets: &'a4 [GraphPartRef],
    pub back_edges: &'a5 [GraphPartEdge],
    pub walker: &'a6 dyn PrevNextWalker,
    pub ignored_edges: &'a7 [GraphPartEdge],
}

impl LoopDetector {
    /// Builds the natural loop of a back edge (Java
    /// `buildNaturalLoop`): header plus all parts that can reach
    /// the tail without passing the header.
    pub(crate) fn build_natural_loop(
        tail: &GraphPartRef,
        header: &GraphPartRef,
        pnw: &dyn PrevNextWalker,
    ) -> Vec<GraphPartRef> {
        let mut natural: Vec<GraphPartRef> = Vec::new();
        if std::rc::Rc::ptr_eq(tail, header) {
            natural.push(header.clone());
            return natural;
        }
        // Membership key set alongside the ordered vec
        // (Java returns a Set); avoids the per-node linear
        // scan that made natural loops quadratic.
        let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
        for seed in [header, tail] {
            if seen.insert(graph_part::part_key(seed)) {
                natural.push(seed.clone());
            }
        }
        let mut stack: Vec<GraphPartRef> = vec![tail.clone()];
        while let Some(part) = stack.pop() {
            for prev in pnw.get_prev(&part) {
                if seen.insert(graph_part::part_key(&prev)) {
                    natural.push(prev.clone());
                    stack.push(prev);
                }
            }
        }
        natural
    }

    /// Reachable parts from one start (Java `getReachable` single
    /// form, back-edge targets included).
    pub(crate) fn get_reachable_one(
        start_part: &GraphPartRef,
        back_edges: &[GraphPartEdge],
        ignored_parts: &[GraphPartRef],
        pnw: &dyn PrevNextWalker,
        ignored_edges: &[GraphPartEdge],
    ) -> Vec<GraphPartRef> {
        Self::get_reachable(
            std::slice::from_ref(start_part),
            back_edges,
            ignored_parts,
            pnw,
            ignored_edges,
            true,
        )
    }

    /// Reachable parts (Java `getReachable`): BFS over `pnw`
    /// nexts skipping ignored/back edges (back-edge targets are
    /// marked visited when `include_back_edge_targets`).
    pub(crate) fn get_reachable(
        start_parts: &[GraphPartRef],
        back_edges: &[GraphPartEdge],
        stop_parts: &[GraphPartRef],
        pnw: &dyn PrevNextWalker,
        ignored_edges: &[GraphPartEdge],
        include_back_edge_targets: bool,
    ) -> Vec<GraphPartRef> {
        // Hash membership mirrors Java's Set-backed
        // getReachable (visited/stop/edges); the vec keeps
        // the same BFS order.
        let mut visited: Vec<GraphPartRef> = Vec::new();
        let mut visited_keys: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::new();
        let stop_keys: std::collections::HashSet<(i32, i32)> =
            stop_parts.iter().map(graph_part::part_key).collect();
        let ignored_keys: std::collections::HashSet<((i32, i32), (i32, i32))> =
            ignored_edges.iter().map(GraphPartEdge::key).collect();
        let back_keys: std::collections::HashSet<((i32, i32), (i32, i32))> =
            back_edges.iter().map(GraphPartEdge::key).collect();
        let mut queue: VecDeque<GraphPartRef> = start_parts.iter().cloned().collect();
        while let Some(part) = queue.pop_front() {
            let part_key = graph_part::part_key(&part);
            if visited_keys.contains(&part_key) {
                continue;
            }
            visited_keys.insert(part_key);
            visited.push(part.clone());
            if stop_keys.contains(&part_key) {
                continue;
            }
            for next in pnw.get_next(&part) {
                let edge_key = (graph_part::part_key(&part), graph_part::part_key(&next));
                if ignored_keys.contains(&edge_key) {
                    continue;
                }
                if back_keys.contains(&edge_key) {
                    let next_key = edge_key.1;
                    if include_back_edge_targets && !visited_keys.contains(&next_key) {
                        visited_keys.insert(next_key);
                        visited.push(next.clone());
                    }
                    continue;
                }
                queue.push_back(next);
            }
        }
        visited
    }

    /// Java `getConditionCompletion`.
    pub(crate) fn get_condition_completion(
        self,
        loop_ref: &LoopRef,
        walker: &dyn PrevNextWalker,
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
    ) -> Option<GraphPartRef> {
        let loop_body = loop_ref.borrow().loop_body.clone();
        let mut part = loop_ref.borrow().loop_continue.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        while let Some(current) = part.clone() {
            if !contains_part(&loop_body, &current) || contains_part(&visited, &current) {
                break;
            }
            visited.push(current.clone());
            let next_parts = walker.get_next(&current);
            for next in &next_parts {
                if next.borrow().start >= self.code_size
                    && !contains_edge(
                        ignored_edges,
                        &GraphPartEdge::new(current.clone(), next.clone()),
                    )
                {
                    return Some(next.clone());
                }
            }
            if next_parts.len() != 1 {
                break;
            }
            let next = next_parts[0].clone();
            let edge = GraphPartEdge::new(current.clone(), next.clone());
            if contains_edge(back_edges, &edge) || contains_edge(ignored_edges, &edge) {
                break;
            }
            part = Some(next);
        }
        None
    }

    /// Java `isSharedPreContinueJoin`.
    #[must_use]
    pub(crate) fn is_shared_pre_continue_join(
        self,
        args: &IsSharedPreContinueJoinArgs<'_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        let IsSharedPreContinueJoinArgs {
            target,
            out_parts,
            abrupt_targets,
            exception_targets,
            back_edges,
            walker,
            ignored_edges,
        } = *args;
        let mut boundaries: Vec<GraphPartRef> = abrupt_targets.to_vec();
        for part in exception_targets {
            part_set_insert(&mut boundaries, part.clone());
        }
        boundaries.retain(|part| !part_eq(part, target));
        let mut continuation = target.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        while continuation.borrow().next_parts.len() == 1 {
            let next = continuation.borrow().next_parts[0].clone();
            if contains_part(&visited, &continuation)
                || contains_part(&boundaries, &next)
                || contains_edge(
                    back_edges,
                    &GraphPartEdge::new(continuation.clone(), next.clone()),
                )
            {
                return false;
            }
            visited.push(continuation.clone());
            continuation = next;
        }
        if continuation.borrow().next_parts.len() <= 1 {
            return false;
        }
        let mut local_exits: Vec<GraphPartRef> = out_parts.to_vec();
        local_exits.retain(|part| !contains_part(&boundaries, part));
        local_exits.len() > 1
            && self
                .find_nearest_common_post_dominator(&FindNearestCommonPostDominatorArgs {
                    start_parts: &local_exits,
                    back_edges,
                    stop_parts: &boundaries,
                    pnw: walker,
                    ignored_edges,
                    excluded_candidates: &boundaries,
                    direct_out_parts: out_parts,
                })
                .is_some_and(|found| part_eq(&found, target))
    }

    /// Java `isSwitchFallthroughExit`.
    pub(crate) fn is_switch_fallthrough_exit(
        loop_ref: &LoopRef,
        exit: &GraphPartRef,
        switch_parts: &[Vec<GraphPartRef>],
        back_edges: &[GraphPartEdge],
        walker: &dyn PrevNextWalker,
    ) -> bool {
        let loop_body = loop_ref.borrow().loop_body.clone();
        for cases in switch_parts {
            if !contains_part(cases, exit) {
                continue;
            }
            let mut dispatch_parts: Vec<GraphPartRef> = loop_body.clone();
            for case_part in cases {
                let refs = case_part.borrow().refs.clone();
                dispatch_parts.retain(|part| contains_part(&refs, part));
            }
            if dispatch_parts.is_empty() {
                continue;
            }
            let reachable = Self::get_reachable_one(exit, back_edges, &[], walker, &[]);
            for case_part in cases {
                if !std::rc::Rc::ptr_eq(case_part, exit)
                    && !contains_part(&loop_body, case_part)
                    && contains_part(&reachable, case_part)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Java `isParentPreContinueOnly` (identity comparisons).
    pub(crate) fn is_parent_pre_continue_only(loop_ref: &LoopRef, part: &GraphPartRef) -> bool {
        let mut is_pre_continue = false;
        let mut current = loop_ref.borrow().parent_loop.clone();
        while let Some(parent) = current {
            let (continue_part, pre_continue, next_parent) = {
                let borrowed = parent.borrow();
                (
                    borrowed.loop_continue.clone(),
                    borrowed.loop_pre_continue.clone(),
                    borrowed.parent_loop.clone(),
                )
            };
            if continue_part
                .as_ref()
                .is_some_and(|p| std::rc::Rc::ptr_eq(p, part))
            {
                return false;
            }
            if pre_continue
                .as_ref()
                .is_some_and(|p| std::rc::Rc::ptr_eq(p, part))
            {
                is_pre_continue = true;
            }
            current = next_parent;
        }
        is_pre_continue
    }

    /// Java `isDeadEnd`.
    pub(crate) fn is_dead_end(
        self,
        loop_ref: &LoopRef,
        out_part: &GraphPartRef,
        back_edges: &[GraphPartEdge],
        walker: &dyn PrevNextWalker,
        ignored_edges: &[GraphPartEdge],
    ) -> bool {
        let loop_body = loop_ref.borrow().loop_body.clone();
        let reachable = Self::get_reachable_one(out_part, back_edges, &[], walker, ignored_edges);
        // Key sets, not linear scans: reachable/loop-body
        // membership here is per part over thousands of
        // parts (Java sets are hash-backed).
        let loop_body_keys = PartKeySet::from_parts(&loop_body);
        let reachable_keys = PartKeySet::from_parts(&reachable);
        for part in &reachable {
            if part.borrow().start >= self.code_size {
                continue;
            }
            for prev in walker.get_prev(part) {
                if prev.borrow().start < 0 {
                    continue;
                }
                if !loop_body_keys.contains(&prev) && !reachable_keys.contains(&prev) {
                    return false;
                }
            }
        }
        true
    }
}
