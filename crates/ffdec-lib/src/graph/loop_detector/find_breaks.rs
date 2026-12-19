// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break finding of `LoopDetector` (split of `LoopDetector.java`
//! at the `findBreaks` seam).
//!
//! Java `Set<GraphPart>` membership is `(start, end)` equality;
//! identity (`==`) checks from Java are `Rc::ptr_eq` where the
//! Java source uses `==`. Logger calls in Java are dropped (no
//! logging port in this crate).

use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::{LoopDetector, add_edge_unique, contains_edge, part_set_insert};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;
use crate::graph::throw_state::ThrowState;

impl LoopDetector {
    /// Finds loop breaks (Java `findBreaks`).
    #[expect(
        clippy::ptr_arg,
        reason = "loops are mutated in place (Java List<Loop> mutation)"
    )]
    pub(crate) fn find_breaks(
        self,
        loops: &mut Vec<LoopRef>,
        back_edges: &[GraphPartEdge],
        throw_states: &[ThrowState],
        ignored_edges: &[GraphPartEdge],
        switch_parts: &[Vec<GraphPartRef>],
        switch_breaks: &[GraphPartRef],
    ) {
        // Java builds `throwEdges` here but never reads it (dead);
        // not ported.
        let basic_walker = crate::graph::basic_prev_next_walker::BasicPrevNextWalker;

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
            let mut outside_edges: Vec<GraphPartEdge> = Vec::new();
            for part in &loop_body {
                for next in walker.get_next(part) {
                    if !contains_part(&loop_body, &next) {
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
            self.find_loop_break(
                loop_ref,
                loop_index,
                &loop_walkers[loop_index],
                &loop_throw_states[loop_index],
                back_edges,
                ignored_edges,
                switch_parts,
                switch_breaks,
                &basic_walker,
            );
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the Java findBreaks per-loop working set"
    )]
    fn find_loop_break(
        self,
        loop_ref: &LoopRef,
        _loop_index: usize,
        walker: &ThrowPrevNextWalker,
        sub_throw_states: &[ThrowState],
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
        switch_parts: &[Vec<GraphPartRef>],
        switch_breaks: &[GraphPartRef],
        basic_walker: &dyn PrevNextWalker,
    ) {
        if loop_ref.borrow().loop_break.is_some() {
            return;
        }
        let loop_body = loop_ref.borrow().loop_body.clone();
        let loop_continue = loop_ref.borrow().loop_continue.clone();
        let edges_outside = loop_ref.borrow().edges_outside.clone();

        let (parent_continues, parent_breaks, natural_parent_continues) =
            Self::collect_parent_context(
                loop_ref,
                &loop_body,
                loop_continue.as_ref(),
                &edges_outside,
                ignored_edges,
                back_edges,
                switch_parts,
                switch_breaks,
                basic_walker,
            );

        let mut exception_targets: Vec<GraphPartRef> = Vec::new();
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
            catch_parts.retain(|part| !contains_part(&parent_continues, part));
            catch_parts.retain(|part| !contains_part(&parent_breaks, part));
            for part in catch_parts {
                part_set_insert(&mut exception_targets, part);
            }
        }

        let mut abrupt_targets: Vec<GraphPartRef> = parent_breaks.clone();
        for part in &parent_continues {
            part_set_insert(&mut abrupt_targets, part.clone());
        }

        let mut out_parts: Vec<GraphPartRef> = Vec::new();
        let mut natural_out_parts: Vec<GraphPartRef> = Vec::new();
        let mut considered_outside_edges: Vec<GraphPartEdge> = Vec::new();
        for edge in &edges_outside {
            if contains_edge(ignored_edges, edge) {
                continue;
            }
            considered_outside_edges.push(edge.clone());
            if !contains_part(&out_parts, &edge.to) {
                out_parts.push(edge.to.clone());
            }
            let from_is_continue = loop_continue
                .as_ref()
                .is_some_and(|part| std::rc::Rc::ptr_eq(&edge.from, part));
            if from_is_continue && !contains_part(&natural_out_parts, &edge.to) {
                natural_out_parts.push(edge.to.clone());
            }
        }

        let classified_abrupt_targets = self.classify_abrupt(
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            &parent_continues,
            &parent_breaks,
            &exception_targets,
            &out_parts,
            &natural_out_parts,
            &natural_parent_continues,
            &mut abrupt_targets,
        );

        let mut excluded_targets: Vec<GraphPartRef> = classified_abrupt_targets.clone();
        for part in &exception_targets {
            part_set_insert(&mut excluded_targets, part.clone());
        }

        let mut local_out_parts: Vec<GraphPartRef> = out_parts.clone();
        local_out_parts.retain(|part| !contains_part(&excluded_targets, part));

        self.select_loop_break(
            loop_ref,
            walker,
            back_edges,
            ignored_edges,
            switch_parts,
            &parent_continues,
            &parent_breaks,
            &exception_targets,
            &mut excluded_targets,
            &mut local_out_parts,
            &out_parts,
            &natural_out_parts,
            &classified_abrupt_targets,
            &considered_outside_edges,
        );
    }

    /// Phase B of `find_loop_break`: abrupt-target classification
    /// (Java inline phases of `findBreaks`).
    #[expect(
        clippy::too_many_arguments,
        reason = "Java findBreaks per-loop working set, split by phase"
    )]
    fn classify_abrupt(
        self,
        loop_ref: &LoopRef,
        walker: &ThrowPrevNextWalker,
        back_edges: &[GraphPartEdge],
        ignored_edges: &[GraphPartEdge],
        parent_continues: &[GraphPartRef],
        parent_breaks: &[GraphPartRef],
        exception_targets: &[GraphPartRef],
        out_parts: &[GraphPartRef],
        natural_out_parts: &[GraphPartRef],
        natural_parent_continues: &[GraphPartRef],
        abrupt_targets: &mut Vec<GraphPartRef>,
    ) -> Vec<GraphPartRef> {
        if natural_out_parts.is_empty() {
            for target in parent_continues {
                if !contains_part(out_parts, target)
                    || contains_part(parent_breaks, target)
                    || target.borrow().next_parts.len() <= 1
                    || !LoopDetector::is_parent_pre_continue_only(loop_ref, target)
                {
                    continue;
                }
                let mut boundaries: Vec<GraphPartRef> = abrupt_targets.clone();
                for part in exception_targets {
                    part_set_insert(&mut boundaries, part.clone());
                }
                boundaries.retain(|part| !part_eq(part, target));
                let mut local_exits: Vec<GraphPartRef> = out_parts.to_vec();
                local_exits.retain(|part| !contains_part(&boundaries, part));
                if local_exits.len() > 1
                    && self
                        .find_nearest_common_post_dominator(
                            &local_exits,
                            back_edges,
                            &boundaries,
                            walker,
                            ignored_edges,
                            &boundaries,
                            out_parts,
                        )
                        .is_some_and(|found| part_eq(&found, target))
                {
                    abrupt_targets.retain(|part| !part_eq(part, target));
                }
            }
        }

        let mut classified_abrupt_targets: Vec<GraphPartRef> = abrupt_targets.clone();
        if !natural_out_parts.is_empty() && !abrupt_targets.is_empty() {
            let mut stop_targets: Vec<GraphPartRef> = abrupt_targets.clone();
            for part in exception_targets {
                part_set_insert(&mut stop_targets, part.clone());
            }
            for part in natural_parent_continues {
                part_set_insert(&mut stop_targets, part.clone());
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
            for part in &natural_continuation {
                part_set_insert(&mut boundary_targets, part.clone());
            }
            for target in parent_continues {
                if contains_part(&natural_continuation, target)
                    && !contains_part(parent_breaks, target)
                    && LoopDetector::is_parent_pre_continue_only(loop_ref, target)
                    && (target.borrow().next_parts.len() > 1
                        || self.is_shared_pre_continue_join(
                            target,
                            out_parts,
                            abrupt_targets,
                            exception_targets,
                            back_edges,
                            walker,
                            ignored_edges,
                        ))
                {
                    abrupt_targets.retain(|part| !part_eq(part, target));
                    classified_abrupt_targets.retain(|part| !part_eq(part, target));
                }
            }
            for out_part in out_parts {
                if contains_part(&boundary_targets, out_part) {
                    continue;
                }
                if LoopDetector::leads_only_to_abrupt_targets(
                    out_part,
                    &boundary_targets,
                    abrupt_targets,
                    back_edges,
                    walker,
                    ignored_edges,
                ) {
                    part_set_insert(&mut classified_abrupt_targets, out_part.clone());
                }
            }
        }

        classified_abrupt_targets
    }
}
