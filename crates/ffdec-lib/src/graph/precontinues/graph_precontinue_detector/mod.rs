// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.graph.precontinues.GraphPrecontinueDetector`:
//! simplifies the part graph (joining single-successor chains,
//! folding if/while shapes) so a loop's precontinue is a single
//! node, then assigns `Loop.loopPreContinue`.
//!
//! Java `Map<GraphPart, Node>` / `List.contains` over parts use
//! `GraphPart` `(start, end)` equality; Rust keys maps by
//! [`part_key`] and membership via `part_eq`.
//! `printGraph` returns the dot text instead of writing to stderr.

use std::collections::{HashMap, HashSet};

use crate::graph::graph_part::{GraphPartRef, part_eq, part_key};
use crate::graph::loop_::LoopRef;
use crate::graph::precontinues::node::NodeKind;
use crate::graph::precontinues::node::{Node, NodeRef, same_node};
use crate::graph::throw_state::ThrowState;

/// Detects precontinues in a graph (Java
/// `GraphPrecontinueDetector`).
#[derive(Debug, Default)]
pub struct GraphPrecontinueDetector;

pub mod folds;

type GraphPartKey = (i32, i32);
pub(crate) type NodeKey = (i32, NodeKind);

pub(crate) fn node_key(node: &NodeRef) -> NodeKey {
    let borrowed = node.borrow();
    (borrowed.get_id(), borrowed.kind)
}

impl GraphPrecontinueDetector {
    /// Constructs a detector (Java implicit constructor).
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Detects precontinues (Java `detectPrecontinues`).
    pub fn detect_precontinues(
        &self,
        heads: &[GraphPartRef],
        all_parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        let something_todo = loops
            .iter()
            .any(|loop_ref| loop_ref.borrow().back_edges.len() == 1);
        if !something_todo {
            return;
        }

        // Java takes a Set<GraphPart>: duplicate equal parts in
        // the input collapse (first occurrence wins).
        let mut unique_parts: Vec<GraphPartRef> = Vec::new();
        for part in all_parts {
            if !unique_parts.iter().any(|known| part_eq(known, part)) {
                unique_parts.push(part.clone());
            }
        }
        let all_parts: &[GraphPartRef] = &unique_parts;
        let mut part_to_node: HashMap<GraphPartKey, NodeRef> = HashMap::new();
        for part in all_parts {
            let node = Node::new();
            node.borrow_mut().graph_part = Some(part.clone());
            part_to_node.insert(part_key(part), node);
        }
        for part in all_parts {
            let Some(node) = part_to_node.get(&part_key(part)).cloned() else {
                continue;
            };
            {
                let part_borrow = part.borrow();
                let mut node_borrow = node.borrow_mut();
                for prev in &part_borrow.refs {
                    if prev.borrow().start < 0 {
                        continue;
                    }
                    if let Some(prev_node) = part_to_node.get(&part_key(prev)) {
                        node_borrow.prev.push(prev_node.clone());
                    }
                }
                for next in &part_borrow.next_parts {
                    if let Some(next_node) = part_to_node.get(&part_key(next)) {
                        node_borrow.next.push(next_node.clone());
                    }
                }
            }
        }
        let mut head_nodes: Vec<NodeRef> = heads
            .iter()
            .filter_map(|head| part_to_node.get(&part_key(head)).cloned())
            .collect();

        loop {
            let mut changed = false;
            if Self::join_nodes(&mut head_nodes) {
                changed = true;
            }
            if Self::check_ifs(&mut head_nodes) {
                changed = true;
            }
            if Self::handle_while(&mut head_nodes) {
                changed = true;
            }
            if !changed {
                break;
            }
        }

        Self::assign_precontinues(loops, &part_to_node, throw_states);
    }

    /// Assigns `loopPreContinue` from the simplified node graph
    /// (final phase of Java `detectPrecontinues`).
    fn assign_precontinues(
        loops: &[LoopRef],
        part_to_node: &HashMap<GraphPartKey, NodeRef>,
        throw_states: &[ThrowState],
    ) {
        let target_parts: Vec<GraphPartRef> = throw_states
            .iter()
            .filter_map(|state| state.target_part.clone())
            .collect();
        for loop_ref in loops {
            Self::assign_one(loop_ref, part_to_node, &target_parts);
        }
    }

    fn assign_one(
        loop_ref: &LoopRef,
        part_to_node: &HashMap<GraphPartKey, NodeRef>,
        target_parts: &[GraphPartRef],
    ) {
        let (back_edge_part, loop_break, loop_continue) = {
            let loop_borrow = loop_ref.borrow();
            if loop_borrow.back_edges.len() != 1 {
                return;
            }
            (
                loop_borrow.back_edges[0].clone(),
                loop_borrow.loop_break.clone(),
                loop_borrow.loop_continue.clone(),
            )
        };
        let Some(mut node) = part_to_node.get(&part_key(&back_edge_part)).cloned() else {
            return;
        };
        let mut whole_loop = false;
        let mut in_try_target = false;
        let mut has_more_nexts = false;
        let mut use_pre_node = false;

        if node.borrow().parent_node.is_none() {
            let prevs = node.borrow().prev.clone();
            if prevs.len() == 1 {
                let prev = prevs[0].clone();
                let prev_nexts = prev.borrow().next.clone();
                if prev_nexts.len() == 2 {
                    let other = if same_node(&prev_nexts[0], &node) {
                        prev_nexts[1].clone()
                    } else {
                        prev_nexts[0].clone()
                    };
                    let other_part = other.borrow().graph_part.clone();
                    if part_eq_opt(other_part.as_ref(), loop_break.as_ref()) && loop_break.is_some()
                    {
                        node = prev;
                        use_pre_node = true;
                    }
                }
            }
        }

        if !use_pre_node {
            let nexts = node.borrow().next.clone();
            if nexts.len() > 1 {
                if nexts.len() == 2 {
                    let first_part = nexts[0].borrow().graph_part.clone();
                    let other = if part_eq_opt(first_part.as_ref(), loop_continue.as_ref()) {
                        nexts[1].clone()
                    } else {
                        nexts[0].clone()
                    };
                    let other_part = other.borrow().graph_part.clone();
                    if !part_eq_opt(other_part.as_ref(), loop_break.as_ref())
                        && loop_break.is_some()
                    {
                        has_more_nexts = true;
                    }
                } else {
                    has_more_nexts = true;
                }
            }
        }

        if contains_target_part(target_parts, node.borrow().graph_part.as_ref()) {
            in_try_target = true;
        }
        if !in_try_target && !has_more_nexts {
            let (walked, whole, in_try) = walk_parents(node, loop_continue.as_ref(), target_parts);
            node = walked;
            whole_loop = whole;
            in_try_target = in_try;
        }
        if !whole_loop && !in_try_target && !has_more_nexts {
            loop_ref
                .borrow_mut()
                .loop_pre_continue
                .clone_from(&node.borrow().graph_part);
        }
    }

    /// Converts the node graph to graphviz text (Java
    /// `printGraph`, which prints to stderr; here returned).
    pub fn print_graph(&self, head_nodes: &[NodeRef]) -> String {
        use std::fmt::Write as _;
        let mut all_nodes: Vec<NodeRef> = Vec::new();
        let mut seen: HashSet<NodeKey> = HashSet::new();
        for head in head_nodes {
            Self::populate_nodes(head, &mut all_nodes, &mut seen);
        }
        let mut sb = String::from("digraph mygraph {\r\n");
        for node in &all_nodes {
            let (id, label, nexts, prevs) = {
                let borrowed = node.borrow();
                (
                    borrowed.get_id(),
                    borrowed.to_string_java(),
                    borrowed.next.clone(),
                    borrowed.prev.clone(),
                )
            };
            let mut label = label;
            for next in &nexts {
                let _ = write!(label, " next {}", next.borrow().to_string_java());
            }
            for prev in &prevs {
                let _ = write!(label, " prev {}", prev.borrow().to_string_java());
            }
            let _ = write!(sb, "node{id}[label=\"{label}\"];\r\n");
            for next in &nexts {
                let _ = write!(sb, "node{id}->node{};\r\n", next.borrow().get_id());
            }
        }
        sb.push_str("}\r\n");
        sb
    }

    fn populate_nodes(node: &NodeRef, populated: &mut Vec<NodeRef>, seen: &mut HashSet<NodeKey>) {
        if !seen.insert(node_key(node)) {
            return;
        }
        populated.push(node.clone());
        let nexts = node.borrow().next.clone();
        for next in &nexts {
            Self::populate_nodes(next, populated, seen);
        }
    }
}

/// Walks parent nodes (Java final-phase parent loop); returns
/// the reached node plus `(whole_loop, in_try_target)`.
fn walk_parents(
    mut node: NodeRef,
    loop_continue: Option<&GraphPartRef>,
    target_parts: &[GraphPartRef],
) -> (NodeRef, bool, bool) {
    loop {
        let parent = node.borrow().parent_node.clone();
        let Some(parent_node) = parent else {
            return (node, false, false);
        };
        node = parent_node;
        let node_part = node.borrow().graph_part.clone();
        if part_eq_opt(node_part.as_ref(), loop_continue) {
            return (node, true, false);
        }
        if contains_target_part(target_parts, node_part.as_ref()) {
            return (node, false, true);
        }
    }
}

/// Whether `part` is a throw target (Java `targetParts.contains`).
fn contains_target_part(target_parts: &[GraphPartRef], part: Option<&GraphPartRef>) -> bool {
    part.is_some_and(|part| target_parts.iter().any(|t| part_eq(t, part)))
}

fn part_eq_opt(a: Option<&GraphPartRef>, b: Option<&GraphPartRef>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => part_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
