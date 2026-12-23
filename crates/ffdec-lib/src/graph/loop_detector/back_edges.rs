// SPDX-License-Identifier: LGPL-3.0-or-later
//! Back-edge discovery of `LoopDetector` (split of
//! `LoopDetector.java` at the back-edge seam): DFS back-edge
//! collection, topological closed-time check, and the
//! ordered-case reachability probe used for switch cases.

use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_detector::{LoopDetector, add_edge_unique, contains_edge};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_state::ThrowState;

impl LoopDetector {
    /// Back edges reachable from `first_part` by DFS over next
    /// parts and throw edges (Java `getBackEdges`); the initial
    /// edge has a null source in Java.
    pub(crate) fn get_back_edges(
        first_part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> Vec<GraphPartEdge> {
        let mut stack: Vec<(Option<GraphPartRef>, GraphPartRef)> = vec![(None, first_part.clone())];
        let mut path_stack: Vec<Vec<GraphPartRef>> = vec![Vec::new()];
        let mut visited: Vec<GraphPartRef> = Vec::new();
        let mut back_edges: Vec<GraphPartEdge> = Vec::new();

        while let Some((from, to)) = stack.pop() {
            let Some(path) = path_stack.pop() else {
                break;
            };
            let on_path = path.iter().any(|part| part_eq(part, &to));
            if on_path && let Some(from_part) = from.clone() {
                add_edge_unique(&mut back_edges, GraphPartEdge::new(from_part, to.clone()));
            }
            if contains_part(&visited, &to) {
                continue;
            }
            visited.push(to.clone());
            let mut sub_path = path;
            sub_path.push(to.clone());
            let next_parts = to.borrow().next_parts.clone();
            for next in &next_parts {
                stack.push((Some(to.clone()), next.clone()));
                path_stack.push(sub_path.clone());
            }
            for state in throw_states {
                if state.is_throwing(&to)
                    && let Some(target) = &state.target_part
                {
                    stack.push((Some(to.clone()), target.clone()));
                    path_stack.push(sub_path.clone());
                }
            }
        }
        back_edges
    }

    pub(crate) fn has_topological_closed_times(
        parts: &[GraphPartRef],
        pnw: &dyn PrevNextWalker,
    ) -> bool {
        for part in parts {
            let closed = part.borrow().closed_time;
            if closed <= 0 {
                return false;
            }
            for next in pnw.get_next(part) {
                if next.borrow().closed_time <= closed {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn graph_part_leads_to_get_prev(
        part1: &GraphPartRef,
        part2: &GraphPartRef,
        back_edges: &[GraphPartEdge],
        pnw: &dyn PrevNextWalker,
        ordered: bool,
    ) -> Option<GraphPartRef> {
        if std::rc::Rc::ptr_eq(part1, part2) {
            return None;
        }
        let mut stack: Vec<GraphPartRef> = vec![part1.clone()];
        let mut visited: Vec<GraphPartRef> = Vec::new();
        while let Some(part) = stack.pop() {
            if ordered && part.borrow().closed_time >= part2.borrow().closed_time {
                continue;
            }
            if contains_part(&visited, &part) {
                continue;
            }
            visited.push(part.clone());
            for next in pnw.get_next(&part) {
                let edge = GraphPartEdge::new(part.clone(), next.clone());
                if contains_edge(back_edges, &edge) {
                    continue;
                }
                if std::rc::Rc::ptr_eq(&next, part2) {
                    return Some(part.clone());
                }
                stack.push(next);
            }
        }
        None
    }
}
