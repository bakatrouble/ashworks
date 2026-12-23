// SPDX-License-Identifier: LGPL-3.0-or-later
//! Exception/abrupt/outside target collection of
//! `LoopDetector::find_loop_break` (split for the
//! layout limit).

use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_detector::{GraphPartKeySet, LoopDetector, contains_edge};
use crate::graph::throw_state::ThrowState;

/// Arguments for [`LoopDetector::collect_loop_break_targets`].
pub(super) struct CollectLoopBreakTargetsInputs<'a> {
    pub(super) sub_throw_states: &'a [ThrowState],
    pub(super) loop_continue: Option<&'a GraphPartRef>,
    pub(super) parent_continues: &'a [GraphPartRef],
    pub(super) parent_breaks: &'a [GraphPartRef],
    pub(super) edges_outside: &'a [GraphPartEdge],
    pub(super) ignored_edges: &'a [GraphPartEdge],
}

/// Targets collected by
/// [`LoopDetector::collect_loop_break_targets`].
pub(super) struct CollectLoopBreakTargets {
    pub(super) exception_targets: Vec<GraphPartRef>,
    pub(super) abrupt_targets: Vec<GraphPartRef>,
    pub(super) out_parts: Vec<GraphPartRef>,
    pub(super) natural_out_parts: Vec<GraphPartRef>,
    pub(super) considered_outside_edges: Vec<GraphPartEdge>,
}

impl LoopDetector {
    /// Exception/abrupt/outside target collection of
    /// `find_loop_break`.
    pub(super) fn collect_loop_break_targets(
        args: &CollectLoopBreakTargetsInputs<'_>,
    ) -> CollectLoopBreakTargets {
        let CollectLoopBreakTargetsInputs {
            sub_throw_states,
            loop_continue,
            parent_continues,
            parent_breaks,
            edges_outside,
            ignored_edges,
        } = args;
        let parent_continue_keys = GraphPartKeySet::from_parts(parent_continues);
        let parent_break_keys = GraphPartKeySet::from_parts(parent_breaks);
        let mut exception_targets: Vec<GraphPartRef> = Vec::new();
        let mut exception_keys = GraphPartKeySet::from_parts(&exception_targets);
        for state in *sub_throw_states {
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

        let mut abrupt_targets: Vec<GraphPartRef> = parent_breaks.to_vec();
        let mut abrupt_keys = GraphPartKeySet::from_parts(&abrupt_targets);
        for part in *parent_continues {
            if abrupt_keys.insert(part) {
                abrupt_targets.push(part.clone());
            }
        }

        let mut out_parts: Vec<GraphPartRef> = Vec::new();
        let mut out_part_keys = GraphPartKeySet::from_parts(&out_parts);
        let mut natural_out_parts: Vec<GraphPartRef> = Vec::new();
        let mut natural_out_keys = GraphPartKeySet::from_parts(&natural_out_parts);
        let mut considered_outside_edges: Vec<GraphPartEdge> = Vec::new();
        for edge in *edges_outside {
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

        CollectLoopBreakTargets {
            exception_targets,
            abrupt_targets,
            out_parts,
            natural_out_parts,
            considered_outside_edges,
        }
    }
}
