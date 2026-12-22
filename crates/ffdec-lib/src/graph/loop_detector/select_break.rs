// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break selection phase of `LoopDetector.findBreaks` (split of
//! `LoopDetector.java` at the selection seam): condition
//! completion, dead-end filtering, reachability collection, and
//! the common-exit / candidate choice.

use crate::graph::graph_part::part_key;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::PartKeySet;
use crate::graph::loop_detector::postdominator::FindNearestCommonPostDominatorArgs;
use crate::graph::loop_detector::{
    LoopDetector, part_set_insert, reach::CandidateResult, reach::compare_candidates,
};
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;

impl LoopDetector {
    /// Phase C of the per-loop break search (Java inline phases of
    /// `findBreaks`): assigns `loopBreak` or leaves it unset.
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub(crate) fn select_loop_break(
        self,
        loop_ref: &LoopRef,
        walker: &ThrowPrevNextWalker,
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
        switch_parts: &[Vec<GraphPartRef>],
        parent_continues: &[GraphPartRef],
        parent_breaks: &[GraphPartRef],
        exception_targets: &[GraphPartRef],
        excluded_targets: &mut Vec<GraphPartRef>,
        local_out_parts: &mut Vec<GraphPartRef>,
        out_parts: &[GraphPartRef],
        natural_out_parts: &[GraphPartRef],
        classified_abrupt_targets: &[GraphPartRef],
        considered_outside_edges: &[GraphPartEdge],
    ) {
        if self.try_condition_completion(
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            local_out_parts,
            classified_abrupt_targets,
            excluded_targets,
            out_parts,
        ) {
            return;
        }

        let (all_out_reachable, all_reachable) = self.collect_reachable_outs(
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            parent_continues,
            parent_breaks,
            exception_targets,
            excluded_targets,
            local_out_parts,
            natural_out_parts,
            considered_outside_edges,
        );
        if all_out_reachable.is_empty() {
            return;
        }

        if let Some(common_exit) =
            self.find_nearest_common_post_dominator(&FindNearestCommonPostDominatorArgs {
                start_parts: local_out_parts,
                back_edges,
                stop_parts: classified_abrupt_targets,
                pnw: walker,
                ignored_edges,
                excluded_candidates: excluded_targets,
                direct_out_parts: out_parts,
            })
        {
            loop_ref.borrow_mut().loop_break = if LoopDetector::is_switch_fallthrough_exit(
                loop_ref,
                &common_exit,
                switch_parts,
                back_edges,
                walker,
            ) {
                None
            } else {
                Some(common_exit)
            };
            return;
        }

        // Java `reachable` sets are hash-backed; key sets
        // built once keep branch counting O(1) per set
        // instead of a linear scan per candidate.
        let reachable_keys: Vec<std::collections::HashSet<(i32, i32)>> = all_reachable
            .iter()
            .map(|reachable| reachable.iter().map(part_key).collect())
            .collect();
        let mut candidate_list: Vec<CandidateResult> = Vec::new();
        for part in &all_out_reachable {
            let part_key = part_key(part);
            let num_branches = i32::try_from(
                reachable_keys
                    .iter()
                    .filter(|keys| keys.contains(&part_key))
                    .count(),
            )
            .unwrap_or(i32::MAX);
            candidate_list.push(CandidateResult {
                part: part.clone(),
                num_branches,
                in_out_parts: contains_part(out_parts, part),
                in_breaks: contains_part(parent_breaks, part),
            });
        }
        candidate_list.sort_by(|a, b| compare_candidates(a, b, out_parts, parent_breaks));
        if let Some(candidate) = candidate_list.first() {
            let chosen = candidate.part.clone();
            loop_ref.borrow_mut().loop_break = if LoopDetector::is_switch_fallthrough_exit(
                loop_ref,
                &chosen,
                switch_parts,
                back_edges,
                walker,
            ) {
                None
            } else {
                Some(chosen)
            };
        }
    }

    /// Dead-end filtering plus reachable-out collection (Java
    /// inline phases of `findBreaks`): mutates `local_out_parts`
    /// and `excluded_targets`, returns the reachable outs and
    /// their per-edge reachable sets.
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    fn collect_reachable_outs(
        self,
        loop_ref: &LoopRef,
        walker: &ThrowPrevNextWalker,
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
        parent_continues: &[GraphPartRef],
        parent_breaks: &[GraphPartRef],
        exception_targets: &[GraphPartRef],
        excluded_targets: &mut Vec<GraphPartRef>,
        local_out_parts: &mut Vec<GraphPartRef>,
        natural_out_parts: &[GraphPartRef],
        considered_outside_edges: &[GraphPartEdge],
    ) -> (Vec<GraphPartRef>, Vec<Vec<GraphPartRef>>) {
        let mut dead_end_out_parts: Vec<GraphPartRef> = Vec::new();
        for out_part in local_out_parts.iter() {
            if self.is_dead_end(loop_ref, out_part, back_edges, walker, ignored_edges) {
                dead_end_out_parts.push(out_part.clone());
            }
        }
        if dead_end_out_parts.len() == local_out_parts.len() {
            dead_end_out_parts.retain(|part| !contains_part(natural_out_parts, part));
        }
        if !dead_end_out_parts.is_empty() && dead_end_out_parts.len() < local_out_parts.len() {
            for part in &dead_end_out_parts.clone() {
                local_out_parts.retain(|existing| !part_eq(existing, part));
                part_set_insert(excluded_targets, part.clone());
            }
        } else {
            dead_end_out_parts.clear();
        }

        let mut all_reachable: Vec<Vec<GraphPartRef>> = Vec::new();
        let mut all_out_reachable: Vec<GraphPartRef> = Vec::new();
        // Key set alongside the ordered vec (Java set
        // semantics): per-part linear scans over the
        // accumulated reachable set are quadratic here.
        let mut all_out_keys = PartKeySet::from_parts(&all_out_reachable);
        for edge in considered_outside_edges {
            let out_part = &edge.to;
            if contains_part(&dead_end_out_parts, out_part) {
                continue;
            }
            let mut reachable = LoopDetector::get_reachable_one(
                out_part,
                back_edges,
                parent_breaks,
                walker,
                ignored_edges,
            );
            if contains_part(parent_continues, out_part) {
                reachable = vec![out_part.clone()];
            }
            for part in &reachable {
                if all_out_keys.insert(part) {
                    all_out_reachable.push(part.clone());
                }
            }
            all_reachable.push(reachable);
        }
        let exception_keys = PartKeySet::from_parts(exception_targets);
        all_out_reachable.retain(|part| !exception_keys.contains(part));

        (all_out_reachable, all_reachable)
    }

    /// Condition-completion exit (Java inline phase of
    /// `findBreaks`): assigns `loopBreak` when the condition can
    /// finish the script at a shared terminating tail.
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    fn try_condition_completion(
        self,
        loop_ref: &LoopRef,
        walker: &ThrowPrevNextWalker,
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
        local_out_parts: &[GraphPartRef],
        classified_abrupt_targets: &[GraphPartRef],
        excluded_targets: &[GraphPartRef],
        out_parts: &[GraphPartRef],
    ) -> bool {
        let condition_completion = if local_out_parts
            .iter()
            .any(|part| part.borrow().start >= self.code_size)
        {
            self.get_condition_completion(loop_ref, walker, back_edges, ignored_edges)
        } else {
            None
        };
        if let Some(completion) = &condition_completion
            && contains_part(local_out_parts, completion)
            && self
                .find_nearest_common_post_dominator(&FindNearestCommonPostDominatorArgs {
                    start_parts: local_out_parts,
                    back_edges,
                    stop_parts: classified_abrupt_targets,
                    pnw: walker,
                    ignored_edges,
                    excluded_candidates: excluded_targets,
                    direct_out_parts: out_parts,
                })
                .is_some_and(|found| part_eq(&found, completion))
        {
            loop_ref.borrow_mut().loop_break = Some(completion.clone());
            return true;
        }
        false
    }
}
