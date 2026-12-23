// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parent continue/break collection of `LoopDetector` (split of
//! `LoopDetector.java` at the `findBreaks` parent-context seam):
//! phase A of the per-loop break search.

use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::{
    GraphPartKeySet, LoopDetector, contains_edge, graph_part_set_insert,
};
use crate::graph::prev_next_walker::PrevNextWalker;

/// Read-only inputs of [`collect_parent_context`].
pub(crate) struct CollectParentContextInputs<'a> {
    pub loop_ref: &'a LoopRef,
    pub loop_body: &'a [GraphPartRef],
    pub loop_continue: Option<&'a GraphPartRef>,
    pub edges_outside: &'a [GraphPartEdge],
    pub ignored_edges: &'a [GraphPartEdge],
    pub back_edges: &'a [GraphPartEdge],
    pub switch_parts: &'a [Vec<GraphPartRef>],
    pub switch_breaks: &'a [GraphPartRef],
}

impl LoopDetector {
    /// Phase A of `find_loop_break`: parent continue/break sets
    /// plus the natural-parent-continue removal and switch-break
    /// dispatch (Java inline phases of `findBreaks`).
    pub(crate) fn collect_parent_context(
        basic_walker: &dyn PrevNextWalker,
        inputs: &CollectParentContextInputs<'_>,
    ) -> (Vec<GraphPartRef>, Vec<GraphPartRef>, Vec<GraphPartRef>) {
        let loop_ref = inputs.loop_ref;
        let loop_body = inputs.loop_body;
        let loop_continue = inputs.loop_continue;
        let edges_outside = inputs.edges_outside;
        let ignored_edges = inputs.ignored_edges;
        let back_edges = inputs.back_edges;
        let switch_parts = inputs.switch_parts;
        let switch_breaks = inputs.switch_breaks;

        let mut parent_continues: Vec<GraphPartRef> = Vec::new();
        let mut parent_breaks: Vec<GraphPartRef> = Vec::new();
        let mut parent = loop_ref.borrow().parent_loop.clone();
        while let Some(parent_loop) = parent {
            let (parent_break, parent_continue, parent_pre, next_parent) = {
                let borrowed = parent_loop.borrow();
                (
                    borrowed.loop_break.clone(),
                    borrowed.loop_continue.clone(),
                    borrowed.loop_pre_continue.clone(),
                    borrowed.parent_loop.clone(),
                )
            };
            if let Some(part) = parent_break {
                graph_part_set_insert(&mut parent_breaks, part);
            }
            if let Some(part) = parent_continue {
                graph_part_set_insert(&mut parent_continues, part);
            }
            if let Some(part) = parent_pre {
                graph_part_set_insert(&mut parent_continues, part);
            }
            parent = next_parent;
        }

        // Natural exit via the loop's own continue part (see the
        // Java comment): remove those parent continues here.
        let mut natural_parent_continues: Vec<GraphPartRef> = Vec::new();
        let mut natural_parent_keys = GraphPartKeySet::from_parts(&natural_parent_continues);
        let direct_parent_continue = loop_ref
            .borrow()
            .parent_loop
            .as_ref()
            .and_then(|parent| parent.borrow().loop_continue.clone());
        for edge in edges_outside {
            let from_is_continue = loop_continue
                .as_ref()
                .is_some_and(|part| std::rc::Rc::ptr_eq(&edge.from, part));
            let to_direct_parent = direct_parent_continue
                .as_ref()
                .is_some_and(|part| std::rc::Rc::ptr_eq(&edge.to, part));
            if from_is_continue
                && !contains_edge(ignored_edges, edge)
                && contains_part(&parent_continues, &edge.to)
                && (LoopDetector::is_parent_pre_continue_only(loop_ref, &edge.to)
                    || to_direct_parent)
            {
                parent_continues.retain(|part| !part_eq(part, &edge.to));
                if natural_parent_keys.insert(&edge.to) {
                    natural_parent_continues.push(edge.to.clone());
                }
            }
        }

        for (i, switch_break) in switch_breaks.iter().enumerate() {
            let mut dispatch_parts: Vec<GraphPartRef> = loop_body.to_vec();
            for case_part in &switch_parts[i] {
                let refs = case_part.borrow().refs.clone();
                let ref_keys = GraphPartKeySet::from_parts(&refs);
                dispatch_parts.retain(|part| ref_keys.contains(part));
            }
            if dispatch_parts.is_empty() {
                for case_part in &switch_parts[i] {
                    let reachable = LoopDetector::get_reachable_one(
                        case_part,
                        back_edges,
                        &[],
                        basic_walker,
                        ignored_edges,
                    );
                    let reachable_keys = GraphPartKeySet::from_parts(&reachable);
                    let hits_continue = loop_continue
                        .as_ref()
                        .is_some_and(|part| reachable_keys.contains(part));
                    if hits_continue {
                        graph_part_set_insert(&mut parent_breaks, switch_break.clone());
                        break;
                    }
                }
            }
        }

        (parent_continues, parent_breaks, natural_parent_continues)
    }
}
