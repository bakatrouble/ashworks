// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.LoopDetector` (split:
//! core detection here, break finding in `find_breaks`, reachability
//! and postdominator helpers in `reach`).
//!
//! Java `Set<GraphPart>`/`Set<GraphPartEdge>` become insertion-
//! ordered `Vec`s with `(start, end)` membership (`part_eq`), as
//! elsewhere in this crate; Java `==` identity checks on parts are
//! `Rc::ptr_eq`. The commented-out Java methods
//! (`findLoopsWithoutHeader`, `getMostCommonPart`, `getCommonPart`,
//! `partLeadsTo`) are not ported.

pub mod abrupt;
pub mod back_edges;
pub mod find_breaks;
pub mod parent_context;
pub mod postdominator;
pub mod reach;
pub mod select_break;

use std::collections::VecDeque;

use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::loop_::{Loop, LoopRef};
use crate::graph::prev_next_walker::PrevNextWalker;
use crate::graph::throw_prev_next_walker::ThrowPrevNextWalker;
use crate::graph::throw_state::ThrowState;

/// Detector of loops (Java `LoopDetector`).
#[derive(Debug, Clone, Copy)]
pub struct LoopDetector {
    /// First instruction position outside the source, when known
    /// (Java `codeSize`; `i32::MAX` when unknown).
    pub code_size: i32,
}

impl Default for LoopDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl LoopDetector {
    /// Creates a detector without a known instruction limit (Java
    /// no-arg constructor).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            code_size: i32::MAX,
        }
    }

    /// Creates a detector with a known code size (Java constructor).
    #[must_use]
    pub const fn with_code_size(code_size: i32) -> Self {
        Self { code_size }
    }

    /// Detects loops (Java `detectLoops`).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 7-argument Java detectLoops"
    )]
    #[allow(
        clippy::ptr_arg,
        reason = "loops are appended and sorted in place (Java List<Loop> mutation)"
    )]
    pub fn detect_loops(
        self,
        heads: &[GraphPartRef],
        loops: &mut Vec<LoopRef>,
        throw_states: &[ThrowState],
        all_parts: &[GraphPartRef],
        switch_parts: &[Vec<GraphPartRef>],
        switch_breaks: &[GraphPartRef],
        detect_breaks: bool,
    ) {
        let pnw = ThrowPrevNextWalker::new(throw_states);

        let back_edges = Self::get_back_edges(&heads[0], throw_states);

        let mut loop_by_header: Vec<(GraphPartRef, LoopRef)> = Vec::new();
        // Header index by `(start, end)` key (Java groups by
        // header equality); body key sets mirror Java's
        // LinkedHashSet loopBody membership (FLEX-248).
        let mut header_index: std::collections::HashMap<(i32, i32), usize> =
            std::collections::HashMap::new();
        for edge in &back_edges {
            let header = edge.to.clone();
            let tail = edge.from.clone();
            let body = Self::build_natural_loop(&tail, &header, &pnw);
            if let Some(&existing_index) =
                header_index.get(&crate::graph::graph_part::part_key(&header))
            {
                let existing_ref = loop_by_header[existing_index].1.clone();
                let mut existing = existing_ref.borrow_mut();
                if !contains_part(&existing.back_edges, &tail) {
                    existing.back_edges.push(tail);
                }
                let mut body_keys: std::collections::HashSet<(i32, i32)> = existing
                    .loop_body
                    .iter()
                    .map(crate::graph::graph_part::part_key)
                    .collect();
                for part in &body {
                    if body_keys.insert(crate::graph::graph_part::part_key(part)) {
                        existing.loop_body.push(part.clone());
                    }
                }
            } else {
                let new_loop = Loop::new(
                    i64::try_from(loops.len()).unwrap_or(0),
                    Some(header.clone()),
                    None,
                );
                {
                    let mut new_loop_borrow = new_loop.borrow_mut();
                    new_loop_borrow.order_part = Some(header.clone());
                    new_loop_borrow.loop_body.clone_from(&body);
                    new_loop_borrow.back_edges.push(tail);
                }
                header_index.insert(
                    crate::graph::graph_part::part_key(&header),
                    loop_by_header.len(),
                );
                loop_by_header.push((header, new_loop.clone()));
                loops.push(new_loop);
            }
        }

        self.compute_parent_loops(loops);
        self.calculate_closed_time(heads, loops);
        loops.sort_by(Self::loop_comparator);
        for (index, loop_ref) in loops.iter().enumerate() {
            loop_ref.borrow_mut().id = i64::try_from(index).unwrap_or(0);
        }

        if !detect_breaks {
            return;
        }

        let ignored_edges =
            Self::compute_ignored_edges(loops, all_parts, switch_parts, &back_edges, &pnw);

        let detector =
            crate::graph::precontinues::graph_precontinue_detector::GraphPrecontinueDetector::new();
        detector.detect_precontinues(heads, all_parts, loops, throw_states);

        self.find_breaks(
            loops,
            &back_edges,
            throw_states,
            &ignored_edges,
            switch_parts,
            switch_breaks,
        );

        loops.sort_by(Self::loop_comparator);
        for (index, loop_ref) in loops.iter().enumerate() {
            loop_ref.borrow_mut().id = i64::try_from(index).unwrap_or(0);
        }

        detector.detect_precontinues(heads, all_parts, loops, throw_states);
    }

    /// Computes ignored switch edges (Java inline phase of
    /// `detectLoops`): grouped/fallthrough case edges plus the
    /// loop-exit exemption.
    fn compute_ignored_edges(
        loops: &[LoopRef],
        all_parts: &[GraphPartRef],
        switch_parts: &[Vec<GraphPartRef>],
        back_edges: &[GraphPartEdge],
        pnw: &dyn PrevNextWalker,
    ) -> Vec<GraphPartEdge> {
        let mut ignored_edges: Vec<GraphPartEdge> = Vec::new();
        let mut multiple_same_case: Vec<GraphPartRef> = Vec::new();
        let ordered_cases =
            !switch_parts.is_empty() && Self::has_topological_closed_times(all_parts, pnw);

        for switch_cases in switch_parts {
            for i in 1..switch_cases.len() {
                let case1 = &switch_cases[i - 1];
                let case2 = &switch_cases[i];
                if std::rc::Rc::ptr_eq(case1, case2) {
                    if !contains_part(&multiple_same_case, case1) {
                        multiple_same_case.push(case1.clone());
                    }
                    continue;
                }
                if let Some(leads_to_prev) =
                    Self::part_leads_to_get_prev(case1, case2, back_edges, pnw, ordered_cases)
                {
                    add_edge_unique(
                        &mut ignored_edges,
                        GraphPartEdge::new(leads_to_prev, case2.clone()),
                    );
                }
            }
        }

        for part in &multiple_same_case {
            let prev = pnw.get_prev(part);
            for prev_part in prev.iter().take(prev.len().saturating_sub(1)) {
                add_edge_unique(
                    &mut ignored_edges,
                    GraphPartEdge::new(prev_part.clone(), part.clone()),
                );
            }
        }

        for loop_ref in loops {
            let (body, edges_outside) = {
                let borrowed = loop_ref.borrow();
                (borrowed.loop_body.clone(), borrowed.edges_outside.clone())
            };
            let _ = edges_outside;
            ignored_edges
                .retain(|edge| !contains_part(&body, &edge.from) || contains_part(&body, &edge.to));
        }

        ignored_edges
    }

    /// Computes parent loops: the smallest strictly-containing
    /// loop body (Java `computeParentLoops`).
    pub fn compute_parent_loops(&self, loops: &[LoopRef]) {
        let n = loops.len();
        // Java `LoopDetector.java:164`: `sets` are the loops'
        // `Set<GraphPart>` bodies and `containsAll` is a hash
        // lookup. Mirror that here with `(start, end)` key sets
        // (FLEX-247: linear scans made this O(loops^2 * body^2)
        // on loop-dense bodies); size comparisons keep using
        // the Vec lengths, as before.
        let body_keys: Vec<std::collections::HashSet<(i32, i32)>> = loops
            .iter()
            .map(|loop_ref| {
                loop_ref
                    .borrow()
                    .loop_body
                    .iter()
                    .map(crate::graph::graph_part::part_key)
                    .collect()
            })
            .collect();
        // Candidates in ascending body size (index order
        // for ties): the first strict superset found is
        // the smallest containing loop, which is exactly
        // the best parent the full scan below selects
        // (FLEX-257: on loop-chain bodies the full scan
        // rechecked every ancestor superset per loop).
        let mut by_size: Vec<usize> = (0..n).collect();
        by_size.sort_by_key(|&j| (body_keys[j].len(), j));
        for i in 0..n {
            let mut best_parent_index: Option<usize> = None;
            for &j in &by_size {
                if i == j {
                    continue;
                }
                let candidate = &body_keys[j];
                if candidate.len() <= body_keys[i].len() {
                    continue;
                }
                if body_keys[i].iter().all(|key| candidate.contains(key)) {
                    best_parent_index = Some(j);
                    break;
                }
            }
            if let Some(best) = best_parent_index {
                loops[i].borrow_mut().parent_loop = Some(loops[best].clone());
            }
        }
    }

    /// Calculates closed times (Java `calculateClosedTime`): a
    /// node closes when all its input edges are visited.
    pub fn calculate_closed_time(&self, heads: &[GraphPartRef], loops: &[LoopRef]) {
        let mut opened_nodes: VecDeque<GraphPartRef> = VecDeque::new();
        // Java closedNodes/visitedEdges are HashSets; key sets
        // keep the same lookups O(1) (FLEX-248). Closed-node
        // membership is `(start, end)` equality (Java
        // `GraphPart` equals); visited edges are identity
        // pairs (Java LevelMapEdge uses `==` on parts).
        let mut closed_nodes: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::new();
        let mut visited_edges: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        let edge_key = |from: &GraphPartRef, to: &GraphPartRef| {
            (
                std::rc::Rc::as_ptr(from).cast::<u8>() as usize,
                std::rc::Rc::as_ptr(to).cast::<u8>() as usize,
            )
        };

        for head in heads {
            for refer in &head.borrow().refs {
                visited_edges.insert(edge_key(refer, head));
            }
        }
        for loop_ref in loops {
            let borrowed = loop_ref.borrow();
            if let Some(continue_part) = &borrowed.loop_continue {
                for back_edge in &borrowed.back_edges {
                    visited_edges.insert(edge_key(back_edge, continue_part));
                }
            }
        }

        let mut closed_time = 1i32;
        for head in heads {
            opened_nodes.push_back(head.clone());
            'opened: while let Some(part) = opened_nodes.pop_front() {
                if closed_nodes.contains(&crate::graph::graph_part::part_key(&part)) {
                    continue;
                }
                let refs = part.borrow().refs.clone();
                for refer in &refs {
                    if !visited_edges.contains(&edge_key(refer, &part)) {
                        continue 'opened;
                    }
                }
                let next_parts = part.borrow().next_parts.clone();
                for next in &next_parts {
                    opened_nodes.push_back(next.clone());
                    visited_edges.insert(edge_key(&part, next));
                }
                closed_nodes.insert(crate::graph::graph_part::part_key(&part));
                part.borrow_mut().closed_time = closed_time;
                closed_time += 1;
            }
        }
    }

    /// Java `LoopComparator`: by order part closed time, then
    /// loops with breaks first, then break closed time descending.
    pub fn loop_comparator(a: &LoopRef, b: &LoopRef) -> std::cmp::Ordering {
        let a_borrow = a.borrow();
        let b_borrow = b.borrow();
        let order_a = a_borrow
            .order_part
            .as_ref()
            .or(a_borrow.loop_continue.as_ref());
        let order_b = b_borrow
            .order_part
            .as_ref()
            .or(b_borrow.loop_continue.as_ref());
        let closed_a = order_a.map_or(0, |part| part.borrow().closed_time);
        let closed_b = order_b.map_or(0, |part| part.borrow().closed_time);
        let ret = closed_a.cmp(&closed_b);
        if ret != std::cmp::Ordering::Equal {
            return ret;
        }
        let break_a = i32::from(a_borrow.loop_break.is_none());
        let break_b = i32::from(b_borrow.loop_break.is_none());
        let ret = break_a.cmp(&break_b);
        if ret != std::cmp::Ordering::Equal {
            return ret;
        }
        if a_borrow.loop_break.is_none() {
            return std::cmp::Ordering::Equal;
        }
        let closed_break_a = a_borrow
            .loop_break
            .as_ref()
            .map_or(0, |part| part.borrow().closed_time);
        let closed_break_b = b_borrow
            .loop_break
            .as_ref()
            .map_or(0, |part| part.borrow().closed_time);
        closed_break_b.cmp(&closed_break_a)
    }
}

/// Adds an edge if not already present (Java `Set.add`).
pub(crate) fn add_edge_unique(edges: &mut Vec<GraphPartEdge>, edge: GraphPartEdge) {
    if !contains_edge(edges, &edge) {
        edges.push(edge);
    }
}

/// Whether the edge list contains `edge` (Java `Set.contains`
/// over `GraphPartEdge` equality).
#[must_use]
pub fn contains_edge(edges: &[GraphPartEdge], edge: &GraphPartEdge) -> bool {
    edges.iter().any(|existing| existing.edge_eq(edge))
}

/// Part-set membership (Java `HashSet<GraphPart>` by
/// `(start, end)`), used across the detector part-files.
pub(crate) fn part_set_contains(parts: &[GraphPartRef], part: &GraphPartRef) -> bool {
    contains_part(parts, part)
}

/// Inserts into a part set if absent (Java `Set.add`).
pub(crate) fn part_set_insert(parts: &mut Vec<GraphPartRef>, part: GraphPartRef) {
    if !contains_part(parts, &part) {
        parts.push(part);
    }
}
