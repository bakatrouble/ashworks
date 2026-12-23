// SPDX-License-Identifier: LGPL-3.0-or-later
//! Natural-outs phase of `find_breaks::classify_abrupt`
//! (split out for the 400-line layout limit).

use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::postdominator::FindNearestCommonPostDominatorInputs;
use crate::graph::loop_detector::{GraphPartKeySet, LoopDetector};
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;

/// Arguments for [`classify_abrupt`].
/// Arguments for the natural-outs phase of
/// `classify_abrupt`.
pub(super) struct ClassifyAbruptNaturalInputs<'a> {
    pub loop_ref: &'a LoopRef,
    pub walker: &'a ThrowPrevNextWalker,
    pub back_edges: &'a [GraphPartEdge],
    pub ignored_edges: &'a [GraphPartEdge],
    pub parent_continues: &'a [GraphPartRef],
    pub exception_targets: &'a [GraphPartRef],
    pub out_parts: &'a [GraphPartRef],
    pub abrupt_targets: &'a mut Vec<GraphPartRef>,
}

impl LoopDetector {
    pub(super) fn classify_abrupt_natural(
        self,
        out_part_keys: &GraphPartKeySet,
        parent_break_keys: &GraphPartKeySet,
        args: ClassifyAbruptNaturalInputs,
    ) {
        let ClassifyAbruptNaturalInputs {
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            parent_continues,
            exception_targets,
            out_parts,
            abrupt_targets,
        } = args;
        for target in parent_continues {
            if !out_part_keys.contains(target)
                || parent_break_keys.contains(target)
                || target.borrow().next_parts.len() <= 1
                || !LoopDetector::is_parent_pre_continue_only(loop_ref, target)
            {
                continue;
            }
            let mut boundaries: Vec<GraphPartRef> = abrupt_targets.clone();
            let mut boundary_keys_set = GraphPartKeySet::from_parts(&boundaries);
            for part in exception_targets {
                if boundary_keys_set.insert(part) {
                    boundaries.push(part.clone());
                }
            }
            boundaries.retain(|part| !part_eq(part, target));
            let mut local_exits: Vec<GraphPartRef> = out_parts.to_vec();
            let boundary_keys = GraphPartKeySet::from_parts(&boundaries);
            local_exits.retain(|part| !boundary_keys.contains(part));
            if local_exits.len() > 1
                && self
                    .find_nearest_common_post_dominator(&FindNearestCommonPostDominatorInputs {
                        start_parts: &local_exits,
                        back_edges,
                        stop_parts: &boundaries,
                        pnw: walker,
                        ignored_edges,
                        excluded_candidates: &boundaries,
                        direct_out_parts: out_parts,
                    })
                    .is_some_and(|found| part_eq(&found, target))
            {
                abrupt_targets.retain(|part| !part_eq(part, target));
            }
        }
    }
}
