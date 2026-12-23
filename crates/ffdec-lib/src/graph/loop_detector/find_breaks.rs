// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break finding of `LoopDetector` (split of `LoopDetector.java`
//! at the `findBreaks` seam).
//!
//! Java `Set<GraphPart>` membership is `(start, end)` equality;
//! identity (`==`) checks from Java are `Rc::ptr_eq` where the
//! Java source uses `==`. Logger calls in Java are dropped (no
//! logging port in this crate).

use crate::graph::basic_prev_next_walker::BasicPrevNextWalker;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::find_breaks_natural::ClassifyAbruptNaturalInputs;
use crate::graph::loop_detector::find_breaks_targets::{
    CollectLoopBreakTargets, CollectLoopBreakTargetsInputs,
};
use crate::graph::loop_detector::parent_context::CollectParentContextInputs;
use crate::graph::loop_detector::reach::IsSharedPreContinueJoinInputs;
use crate::graph::loop_detector::select_break::{SelectLoopBreakInputs, SelectLoopBreakOutputs};
use crate::graph::loop_detector::{GraphPartKeySet, LoopDetector, add_edge_unique};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;
use crate::graph::throw_state::ThrowState;

/// Read-only inputs of [`classify_abrupt`].
struct ClassifyAbruptInputs<'a> {
    pub loop_ref: &'a LoopRef,
    pub walker: &'a ThrowPrevNextWalker,
    pub back_edges: &'a [GraphPartEdge],
    pub ignored_edges: &'a [GraphPartEdge],
    pub parent_continues: &'a [GraphPartRef],
    pub parent_breaks: &'a [GraphPartRef],
    pub exception_targets: &'a [GraphPartRef],
    pub out_parts: &'a [GraphPartRef],
}

/// Mutable outputs of [`classify_abrupt`].
struct ClassifyAbruptOutputs<'a> {
    pub abrupt_targets: &'a mut Vec<GraphPartRef>,
}

/// Read-only inputs of [`find_loop_break`].
struct FindLoopBreakInputs<'a> {
    pub loop_ref: &'a LoopRef,
    pub walker: &'a ThrowPrevNextWalker,
    pub sub_throw_states: &'a [ThrowState],
    pub back_edges: &'a [GraphPartEdge],
    pub ignored_edges: &'a [GraphPartEdge],
    pub switch_parts: &'a [Vec<GraphPartRef>],
    pub switch_breaks: &'a [GraphPartRef],
    pub basic_walker: &'a dyn PrevNextWalker,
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
            let loop_body_keys = GraphPartKeySet::from_parts(&loop_body);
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
            self.find_loop_break(&FindLoopBreakInputs {
                loop_ref,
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

    fn find_loop_break(self, inputs: &FindLoopBreakInputs<'_>) {
        let loop_ref = inputs.loop_ref;
        let walker = inputs.walker;
        let sub_throw_states = inputs.sub_throw_states;
        let back_edges = inputs.back_edges;
        let ignored_edges = inputs.ignored_edges;
        let switch_parts = inputs.switch_parts;
        let switch_breaks = inputs.switch_breaks;
        let basic_walker = inputs.basic_walker;

        if loop_ref.borrow().loop_break.is_some() {
            return;
        }
        let loop_body = loop_ref.borrow().loop_body.clone();
        let loop_continue = loop_ref.borrow().loop_continue.clone();
        let edges_outside = loop_ref.borrow().edges_outside.clone();

        let (parent_continues, parent_breaks, natural_parent_continues) =
            Self::collect_parent_context(
                basic_walker,
                &CollectParentContextInputs {
                    loop_ref,
                    loop_body: &loop_body,
                    loop_continue: loop_continue.as_ref(),
                    edges_outside: &edges_outside,
                    ignored_edges,
                    back_edges,
                    switch_parts,
                    switch_breaks,
                },
            );

        let CollectLoopBreakTargets {
            exception_targets,
            mut abrupt_targets,
            out_parts,
            natural_out_parts,
            considered_outside_edges,
        } = Self::collect_loop_break_targets(&CollectLoopBreakTargetsInputs {
            sub_throw_states,
            loop_continue: loop_continue.as_ref(),
            parent_continues: &parent_continues,
            parent_breaks: &parent_breaks,
            edges_outside: &edges_outside,
            ignored_edges,
        });

        let classified_abrupt_targets = self.classify_abrupt(
            &natural_out_parts,
            &natural_parent_continues,
            &ClassifyAbruptInputs {
                loop_ref,
                walker,
                back_edges,
                ignored_edges,
                parent_continues: &parent_continues,
                parent_breaks: &parent_breaks,
                exception_targets: &exception_targets,
                out_parts: &out_parts,
            },
            &mut ClassifyAbruptOutputs {
                abrupt_targets: &mut abrupt_targets,
            },
        );

        let mut excluded_targets: Vec<GraphPartRef> = classified_abrupt_targets.clone();
        let mut excluded_target_keys = GraphPartKeySet::from_parts(&excluded_targets);
        for part in &exception_targets {
            if excluded_target_keys.insert(part) {
                excluded_targets.push(part.clone());
            }
        }

        let mut local_out_parts: Vec<GraphPartRef> = out_parts.clone();
        let excluded_keys = GraphPartKeySet::from_parts(&excluded_targets);
        local_out_parts.retain(|part| !excluded_keys.contains(part));

        self.select_loop_break(
            &out_parts,
            &natural_out_parts,
            &classified_abrupt_targets,
            &considered_outside_edges,
            &SelectLoopBreakInputs {
                loop_ref,
                walker,
                back_edges,
                ignored_edges,
                switch_parts,
                parent_continues: &parent_continues,
                parent_breaks: &parent_breaks,
                exception_targets: &exception_targets,
            },
            &mut SelectLoopBreakOutputs {
                excluded_targets: &mut excluded_targets,
                local_out_parts: &mut local_out_parts,
            },
        );
    }

    /// Phase B of `find_loop_break`: abrupt-target classification
    /// (Java inline phases of `findBreaks`).
    fn classify_abrupt(
        self,
        natural_out_parts: &[GraphPartRef],
        natural_parent_continues: &[GraphPartRef],
        inputs: &ClassifyAbruptInputs<'_>,
        outputs: &mut ClassifyAbruptOutputs<'_>,
    ) -> Vec<GraphPartRef> {
        let loop_ref = inputs.loop_ref;
        let walker = inputs.walker;
        let back_edges = inputs.back_edges;
        let ignored_edges = inputs.ignored_edges;
        let parent_continues = inputs.parent_continues;
        let parent_breaks = inputs.parent_breaks;
        let exception_targets = inputs.exception_targets;
        let out_parts = inputs.out_parts;
        let abrupt_targets = &mut *outputs.abrupt_targets;

        let out_part_keys = GraphPartKeySet::from_parts(out_parts);
        let parent_break_keys = GraphPartKeySet::from_parts(parent_breaks);
        if natural_out_parts.is_empty() {
            self.classify_abrupt_natural(
                &out_part_keys,
                &parent_break_keys,
                ClassifyAbruptNaturalInputs {
                    loop_ref,
                    walker,
                    back_edges,
                    ignored_edges,
                    parent_continues,
                    exception_targets,
                    out_parts,
                    abrupt_targets: &mut *abrupt_targets,
                },
            );
        }

        let mut classified_abrupt_targets: Vec<GraphPartRef> = abrupt_targets.clone();
        if !natural_out_parts.is_empty() && !abrupt_targets.is_empty() {
            let mut stop_targets: Vec<GraphPartRef> = abrupt_targets.clone();
            let mut stop_target_keys = GraphPartKeySet::from_parts(&stop_targets);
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
            let mut boundary_target_insert_keys = GraphPartKeySet::from_parts(&boundary_targets);
            for part in &natural_continuation {
                if boundary_target_insert_keys.insert(part) {
                    boundary_targets.push(part.clone());
                }
            }
            let natural_continuation_keys = GraphPartKeySet::from_parts(&natural_continuation);
            for target in parent_continues {
                if natural_continuation_keys.contains(target)
                    && !parent_break_keys.contains(target)
                    && LoopDetector::is_parent_pre_continue_only(loop_ref, target)
                    && (target.borrow().next_parts.len() > 1
                        || self.is_shared_pre_continue_join(&IsSharedPreContinueJoinInputs {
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
            let boundary_target_keys = GraphPartKeySet::from_parts(&boundary_targets);
            let mut classified_keys = GraphPartKeySet::from_parts(&classified_abrupt_targets);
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
