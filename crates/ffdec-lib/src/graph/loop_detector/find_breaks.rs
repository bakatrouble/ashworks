// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break finding of `LoopDetector` (split of `LoopDetector.java`
//! at the `findBreaks` seam).
//!
//! Java `Set<GraphPart>` membership is `(start, end)` equality;
//! identity (`==`) checks from Java are `Rc::ptr_eq` where the
//! Java source uses `==`. Logger calls in Java are dropped (no
//! logging port in this crate).

use crate::graph::basic_prev_next_walker::BasicPrevNextWalker;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::parent_context::CollectParentContextArgs;
use crate::graph::loop_detector::postdominator::FindNearestCommonPostDominatorArgs;
use crate::graph::loop_detector::reach::IsSharedPreContinueJoinArgs;
use crate::graph::loop_detector::select_break::SelectLoopBreakArgs;
use crate::graph::loop_detector::{LoopDetector, PartKeySet, add_edge_unique, contains_edge};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;
use crate::graph::throw_state::ThrowState;

/// Arguments for [`classify_abrupt`].
struct ClassifyAbruptArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11> {
    pub loop_ref: &'a1 LoopRef,
    pub walker: &'a2 ThrowPrevNextWalker,
    pub back_edges: &'a3 [GraphPartEdge],
    pub ignored_edges: &'a4 [GraphPartEdge],
    pub parent_continues: &'a5 [GraphPartRef],
    pub parent_breaks: &'a6 [GraphPartRef],
    pub exception_targets: &'a7 [GraphPartRef],
    pub out_parts: &'a8 [GraphPartRef],
    pub natural_out_parts: &'a9 [GraphPartRef],
    pub natural_parent_continues: &'a10 [GraphPartRef],
    pub abrupt_targets: &'a11 mut Vec<GraphPartRef>,
}

/// Arguments for [`find_loop_break`].
struct FindLoopBreakArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub loop_ref: &'a1 LoopRef,
    pub loop_index: usize,
    pub walker: &'a2 ThrowPrevNextWalker,
    pub sub_throw_states: &'a3 [ThrowState],
    pub back_edges: &'a4 [GraphPartEdge],
    pub ignored_edges: &'a5 [GraphPartEdge],
    pub switch_parts: &'a6 [Vec<GraphPartRef>],
    pub switch_breaks: &'a7 [GraphPartRef],
    pub basic_walker: &'a8 dyn PrevNextWalker,
}

impl LoopDetector {
    /// Finds loop breaks (Java `findBreaks`).
    pub(crate) fn find_breaks(
        self,
        loops: &mut [LoopRef],
        back_edges: &[GraphPartEdge],
        throw_states: &[ThrowState],
        ignored_edges: &[GraphPartEdge],
        switch_parts: &[Vec<GraphPartRef>],
        switch_breaks: &[GraphPartRef],
    ) {
        // Java builds `throwEdges` here but never reads it (dead);
        // not ported.
        let basic_walker = BasicPrevNextWalker;

        // Per-loop walkers / sub throw states (Java LinkedHashMaps
        // keyed by loop identity; parallel Vecs by loop index).
        let mut loop_walkers: Vec<ThrowPrevNextWalker> = Vec::new();
        let mut loop_throw_states: Vec<Vec<ThrowState>> = Vec::new();
        for loop_ref in loops.iter() {
            let loop_continue = loop_ref.borrow().loop_continue.clone();
            let mut sub_throw_states: Vec<ThrowState> = Vec::new();
            for state in throw_states {
                let contains = loop_continue
                    .as_ref()
                    .is_some_and(|part| state.is_throwing(part));
                // Java also checks catchParts.contains (commented
                // out there — no effect).
                if !contains {
                    sub_throw_states.push(state.clone());
                }
            }
            let walker = ThrowPrevNextWalker::new(&sub_throw_states);
            loop_walkers.push(walker);
            loop_throw_states.push(sub_throw_states);
        }

        // Outside edges per loop.
        for (index, loop_ref) in loops.iter().enumerate() {
            let walker = &loop_walkers[index];
            let loop_body = loop_ref.borrow().loop_body.clone();
            let loop_body_keys = PartKeySet::from_parts(&loop_body);
            let mut outside_edges: Vec<GraphPartEdge> = Vec::new();
            for part in &loop_body {
                for next in walker.get_next(part) {
                    if !loop_body_keys.contains(&next) {
                        add_edge_unique(
                            &mut outside_edges,
                            GraphPartEdge::new(part.clone(), next.clone()),
                        );
                    }
                }
            }
            loop_ref.borrow_mut().edges_outside = outside_edges;
        }

        for (loop_index, loop_ref) in loops.iter().enumerate() {
            self.find_loop_break(&FindLoopBreakArgs {
                loop_ref,
                loop_index,
                walker: &loop_walkers[loop_index],
                sub_throw_states: &loop_throw_states[loop_index],
                back_edges,
                ignored_edges,
                switch_parts,
                switch_breaks,
                basic_walker: &basic_walker,
            });
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    fn find_loop_break(self, args: &FindLoopBreakArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
        let FindLoopBreakArgs {
            loop_ref,
            loop_index: _loop_index,
            walker,
            sub_throw_states,
            back_edges,
            ignored_edges,
            switch_parts,
            switch_breaks,
            basic_walker,
        } = *args;
        if loop_ref.borrow().loop_break.is_some() {
            return;
        }
        let loop_body = loop_ref.borrow().loop_body.clone();
        let loop_continue = loop_ref.borrow().loop_continue.clone();
        let edges_outside = loop_ref.borrow().edges_outside.clone();

        let (parent_continues, parent_breaks, natural_parent_continues) =
            Self::collect_parent_context(&CollectParentContextArgs {
                loop_ref,
                loop_body: &loop_body,
                loop_continue: loop_continue.as_ref(),
                edges_outside: &edges_outside,
                ignored_edges,
                back_edges,
                switch_parts,
                switch_breaks,
                basic_walker,
            });

        let parent_continue_keys = PartKeySet::from_parts(&parent_continues);
        let parent_break_keys = PartKeySet::from_parts(&parent_breaks);
        let mut exception_targets: Vec<GraphPartRef> = Vec::new();
        let mut exception_keys = PartKeySet::from_parts(&exception_targets);
        for state in sub_throw_states {
            let mut catch_parts: Vec<GraphPartRef> = state.catch_parts.clone();
            if catch_parts.is_empty()
                && let Some(target) = &state.target_part
            {
                catch_parts.push(target.clone());
            }
            if loop_continue
                .as_ref()
                .is_some_and(|part| contains_part(&catch_parts, part))
            {
                continue;
            }
            catch_parts.retain(|part| !parent_continue_keys.contains(part));
            catch_parts.retain(|part| !parent_break_keys.contains(part));
            for part in catch_parts {
                if exception_keys.insert(&part) {
                    exception_targets.push(part);
                }
            }
        }

        let mut abrupt_targets: Vec<GraphPartRef> = parent_breaks.clone();
        let mut abrupt_keys = PartKeySet::from_parts(&abrupt_targets);
        for part in &parent_continues {
            if abrupt_keys.insert(part) {
                abrupt_targets.push(part.clone());
            }
        }

        let mut out_parts: Vec<GraphPartRef> = Vec::new();
        let mut out_part_keys = PartKeySet::from_parts(&out_parts);
        let mut natural_out_parts: Vec<GraphPartRef> = Vec::new();
        let mut natural_out_keys = PartKeySet::from_parts(&natural_out_parts);
        let mut considered_outside_edges: Vec<GraphPartEdge> = Vec::new();
        for edge in &edges_outside {
            if contains_edge(ignored_edges, edge) {
                continue;
            }
            considered_outside_edges.push(edge.clone());
            if out_part_keys.insert(&edge.to) {
                out_parts.push(edge.to.clone());
            }
            let from_is_continue = loop_continue
                .as_ref()
                .is_some_and(|part| std::rc::Rc::ptr_eq(&edge.from, part));
            if from_is_continue && natural_out_keys.insert(&edge.to) {
                natural_out_parts.push(edge.to.clone());
            }
        }

        let classified_abrupt_targets = self.classify_abrupt(ClassifyAbruptArgs {
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            parent_continues: &parent_continues,
            parent_breaks: &parent_breaks,
            exception_targets: &exception_targets,
            out_parts: &out_parts,
            natural_out_parts: &natural_out_parts,
            natural_parent_continues: &natural_parent_continues,
            abrupt_targets: &mut abrupt_targets,
        });

        let mut excluded_targets: Vec<GraphPartRef> = classified_abrupt_targets.clone();
        let mut excluded_target_keys = PartKeySet::from_parts(&excluded_targets);
        for part in &exception_targets {
            if excluded_target_keys.insert(part) {
                excluded_targets.push(part.clone());
            }
        }

        let mut local_out_parts: Vec<GraphPartRef> = out_parts.clone();
        let excluded_keys = PartKeySet::from_parts(&excluded_targets);
        local_out_parts.retain(|part| !excluded_keys.contains(part));

        self.select_loop_break(SelectLoopBreakArgs {
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            switch_parts,
            parent_continues: &parent_continues,
            parent_breaks: &parent_breaks,
            exception_targets: &exception_targets,
            excluded_targets: &mut excluded_targets,
            local_out_parts: &mut local_out_parts,
            out_parts: &out_parts,
            natural_out_parts: &natural_out_parts,
            classified_abrupt_targets: &classified_abrupt_targets,
            considered_outside_edges: &considered_outside_edges,
        });
    }

    /// Phase B of `find_loop_break`: abrupt-target classification
    /// (Java inline phases of `findBreaks`).
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    fn classify_abrupt(
        self,
        args: ClassifyAbruptArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Vec<GraphPartRef> {
        let ClassifyAbruptArgs {
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            parent_continues,
            parent_breaks,
            exception_targets,
            out_parts,
            natural_out_parts,
            natural_parent_continues,
            abrupt_targets,
        } = args;
        let out_part_keys = PartKeySet::from_parts(out_parts);
        let parent_break_keys = PartKeySet::from_parts(parent_breaks);
        if natural_out_parts.is_empty() {
            for target in parent_continues {
                if !out_part_keys.contains(target)
                    || parent_break_keys.contains(target)
                    || target.borrow().next_parts.len() <= 1
                    || !LoopDetector::is_parent_pre_continue_only(loop_ref, target)
                {
                    continue;
                }
                let mut boundaries: Vec<GraphPartRef> = abrupt_targets.clone();
                let mut boundary_keys_set = PartKeySet::from_parts(&boundaries);
                for part in exception_targets {
                    if boundary_keys_set.insert(part) {
                        boundaries.push(part.clone());
                    }
                }
                boundaries.retain(|part| !part_eq(part, target));
                let mut local_exits: Vec<GraphPartRef> = out_parts.to_vec();
                let boundary_keys = PartKeySet::from_parts(&boundaries);
                local_exits.retain(|part| !boundary_keys.contains(part));
                if local_exits.len() > 1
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
                {
                    abrupt_targets.retain(|part| !part_eq(part, target));
                }
            }
        }

        let mut classified_abrupt_targets: Vec<GraphPartRef> = abrupt_targets.clone();
        if !natural_out_parts.is_empty() && !abrupt_targets.is_empty() {
            let mut stop_targets: Vec<GraphPartRef> = abrupt_targets.clone();
            let mut stop_target_keys = PartKeySet::from_parts(&stop_targets);
            for part in exception_targets {
                if stop_target_keys.insert(part) {
                    stop_targets.push(part.clone());
                }
            }
            for part in natural_parent_continues {
                if stop_target_keys.insert(part) {
                    stop_targets.push(part.clone());
                }
            }
            let mut boundary_targets: Vec<GraphPartRef> = stop_targets.clone();
            let natural_continuation = LoopDetector::get_reachable(
                natural_out_parts,
                back_edges,
                &stop_targets,
                walker,
                ignored_edges,
                false,
            );
            let mut boundary_target_insert_keys = PartKeySet::from_parts(&boundary_targets);
            for part in &natural_continuation {
                if boundary_target_insert_keys.insert(part) {
                    boundary_targets.push(part.clone());
                }
            }
            let natural_continuation_keys = PartKeySet::from_parts(&natural_continuation);
            for target in parent_continues {
                if natural_continuation_keys.contains(target)
                    && !parent_break_keys.contains(target)
                    && LoopDetector::is_parent_pre_continue_only(loop_ref, target)
                    && (target.borrow().next_parts.len() > 1
                        || self.is_shared_pre_continue_join(&IsSharedPreContinueJoinArgs {
                            target,
                            out_parts,
                            abrupt_targets,
                            exception_targets,
                            back_edges,
                            walker,
                            ignored_edges,
                        }))
                {
                    abrupt_targets.retain(|part| !part_eq(part, target));
                    classified_abrupt_targets.retain(|part| !part_eq(part, target));
                }
            }
            let boundary_target_keys = PartKeySet::from_parts(&boundary_targets);
            let mut classified_keys = PartKeySet::from_parts(&classified_abrupt_targets);
            for out_part in out_parts {
                if boundary_target_keys.contains(out_part) {
                    continue;
                }
                if LoopDetector::leads_only_to_abrupt_targets(
                    out_part,
                    &boundary_targets,
                    abrupt_targets,
                    back_edges,
                    walker,
                    ignored_edges,
                ) && classified_keys.insert(out_part)
                {
                    classified_abrupt_targets.push(out_part.clone());
                }
            }
        }

        classified_abrupt_targets
    }
}
