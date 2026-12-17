// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part population / copying / resetting of `Graph` (split of
//! `Graph.java`): `populateParts`, `deepCopy`, `resetGraph`.
//! Java `Set<GraphPart>` membership is `(start, end)` equality
//! via [`contains_part`], as elsewhere in this crate.

use std::collections::VecDeque;

use crate::graph::graph_part::{GraphPart, GraphPartRef, contains_part, part_eq};

/// Populates all parts reachable from `part` (Java static
/// `populateParts`): breadth-first over `nextParts`.
pub fn populate_parts(part: &GraphPartRef, all_parts: &mut Vec<GraphPartRef>) {
    if contains_part(all_parts, part) {
        return;
    }
    all_parts.push(part.clone());
    let mut queue: VecDeque<GraphPartRef> = VecDeque::new();
    queue.push_back(part.clone());
    while let Some(current) = queue.pop_front() {
        for next in current.borrow().next_parts.clone() {
            if !contains_part(all_parts, &next) {
                all_parts.push(next.clone());
                queue.push_back(next);
            }
        }
    }
}

/// Deep-copies a part subgraph (Java `deepCopy`): copies are
/// memoized by part equality (Java `HashMap<GraphPart, GraphPart>`).
#[must_use]
pub fn deep_copy(part: &GraphPartRef) -> GraphPartRef {
    deep_copy_inner(part, &mut Vec::new())
}

fn deep_copy_inner(
    part: &GraphPartRef,
    copies: &mut Vec<(GraphPartRef, GraphPartRef)>,
) -> GraphPartRef {
    if let Some((_, copy)) = copies.iter().find(|(known, _)| part_eq(known, part)) {
        return copy.clone();
    }
    let (start, end, path, nexts, refs) = {
        let borrowed = part.borrow();
        (
            borrowed.start,
            borrowed.end,
            borrowed.path.clone(),
            borrowed.next_parts.clone(),
            borrowed.refs.clone(),
        )
    };
    let copy = GraphPart::new(start, end);
    copy.borrow_mut().path = path;
    copies.push((part.clone(), copy.clone()));
    let copied_nexts: Vec<GraphPartRef> = nexts
        .iter()
        .map(|next| deep_copy_inner(next, copies))
        .collect();
    copy.borrow_mut().next_parts = copied_nexts;
    let copied_refs: Vec<GraphPartRef> = refs
        .iter()
        .map(|next| deep_copy_inner(next, copies))
        .collect();
    copy.borrow_mut().refs = copied_refs;
    copy
}

/// Resets paths in a subgraph (Java `resetGraph`): each
/// unvisited successor's path becomes `part.path.sub(pos, end)`.
pub fn reset_graph(part: &GraphPartRef, visited: &mut Vec<GraphPartRef>) {
    if contains_part(visited, part) {
        return;
    }
    visited.push(part.clone());
    let nexts = part.borrow().next_parts.clone();
    for (pos, next) in nexts.iter().enumerate() {
        let pos = i32::try_from(pos).unwrap_or(i32::MAX);
        if !contains_part(visited, next) {
            let end = next.borrow().end;
            let new_path = part.borrow().path.sub(pos, end);
            next.borrow_mut().path = new_path;
        }
        reset_graph(next, visited);
    }
}
