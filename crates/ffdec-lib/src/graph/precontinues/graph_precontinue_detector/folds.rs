// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fold passes of `GraphPrecontinueDetector` (split of
//! `GraphPrecontinueDetector.java` at the pass seam):
//! `joinNodes`, `checkIfs`, `handleWhile` and the if-shape test.

use std::collections::HashSet;

use super::{GraphPrecontinueDetector, NodeKey, node_key};
use crate::graph::precontinues::do_while_node::do_while_node;
use crate::graph::precontinues::if_node::if_node;
use crate::graph::precontinues::joined_node::joined_node;
use crate::graph::precontinues::node::{Node, NodeRef, contains_node, same_node};
use crate::graph::precontinues::while_node::while_node;

impl GraphPrecontinueDetector {
    pub(crate) fn handle_while(head_nodes: &mut [NodeRef]) -> bool {
        let mut visited: HashSet<NodeKey> = HashSet::new();
        let mut num_changed = 0i32;
        for head in head_nodes.iter_mut() {
            let new_head = Self::handle_while_node(head, &mut visited, &mut num_changed);
            *head = new_head;
        }
        num_changed > 0
    }

    pub(crate) fn handle_while_node(
        node: &NodeRef,
        visited: &mut HashSet<NodeKey>,
        num_while: &mut i32,
    ) -> NodeRef {
        if !visited.insert(node_key(node)) {
            return node.clone();
        }
        let mut result = node.clone();

        let (has_self_prev, has_self_next, next_len) = {
            let borrowed = node.borrow();
            (
                contains_node(&borrowed.prev, node),
                contains_node(&borrowed.next, node),
                borrowed.next.len(),
            )
        };
        if has_self_prev && has_self_next && next_len == 2 {
            // do..while
            let do_while = do_while_node();
            {
                let mut new_node = do_while.borrow_mut();
                new_node.body = Some(node.clone());
                new_node.graph_part.clone_from(&node.borrow().graph_part);
                new_node.prev = node
                    .borrow()
                    .prev
                    .iter()
                    .filter(|prev| !same_node(prev, node))
                    .cloned()
                    .collect();
                new_node.next = node
                    .borrow()
                    .next
                    .iter()
                    .filter(|next| !same_node(next, node))
                    .cloned()
                    .collect();
            }
            Node::replace_prevs(node, &do_while);
            Node::replace_nexts(node, &do_while);
            Node::remove_from_graph(node);
            node.borrow_mut().parent_node = Some(do_while.clone());
            result = do_while;
            *num_while += 1;
        } else {
            // while
            let nexts = node.borrow().next.clone();
            let mut body_node: Option<NodeRef> = None;
            let mut break_node: Option<NodeRef> = None;
            if nexts.len() == 2 {
                let first_nexts = nexts[0].borrow().next.clone();
                let first_prevs_len = nexts[0].borrow().prev.len();
                if first_nexts.len() == 1
                    && same_node(&first_nexts[0], node)
                    && first_prevs_len == 1
                {
                    break_node = Some(nexts[1].clone());
                    body_node = Some(nexts[0].clone());
                } else {
                    let second_nexts = nexts[1].borrow().next.clone();
                    let second_prevs_len = nexts[1].borrow().prev.len();
                    if second_nexts.len() == 1
                        && same_node(&second_nexts[0], node)
                        && second_prevs_len == 1
                    {
                        break_node = Some(nexts[0].clone());
                        body_node = Some(nexts[1].clone());
                    }
                }
            }
            if let (Some(body), Some(break_ref)) = (body_node, break_node) {
                let while_node_ref = while_node();
                body.borrow_mut().parent_node = Some(while_node_ref.clone());
                while_node_ref
                    .borrow_mut()
                    .graph_part
                    .clone_from(&node.borrow().graph_part);
                while_node_ref.borrow_mut().body = Some(body.clone());
                Node::remove_from_graph(&body);
                while_node_ref
                    .borrow_mut()
                    .prev
                    .clone_from(&node.borrow().prev);
                Node::replace_prevs(node, &while_node_ref);
                Node::replace_nexts(node, &while_node_ref);
                while_node_ref.borrow_mut().next.push(break_ref);
                result = while_node_ref;
                *num_while += 1;
            }
        }

        let nexts = result.borrow().next.clone();
        for next in &nexts {
            Self::handle_while_node(next, visited, num_while);
        }
        result
    }

    pub(crate) fn join_nodes(head_nodes: &mut [NodeRef]) -> bool {
        let mut visited: HashSet<NodeKey> = HashSet::new();
        let mut num_changed = 0i32;
        for head in head_nodes.iter_mut() {
            let new_head = Self::join_nodes_node(head, &mut visited, &mut num_changed);
            *head = new_head;
        }
        num_changed > 0
    }

    pub(crate) fn join_nodes_node(
        node: &NodeRef,
        visited: &mut HashSet<NodeKey>,
        num_joined: &mut i32,
    ) -> NodeRef {
        if !visited.insert(node_key(node)) {
            return node.clone();
        }
        let mut current = node.clone();
        let mut node_list: Vec<NodeRef> = vec![current.clone()];
        loop {
            let (next_len, only_next) = {
                let borrowed = current.borrow();
                (borrowed.next.len(), borrowed.next.first().cloned())
            };
            let Some(next_node) = only_next else { break };
            if next_len != 1
                || next_node.borrow().prev.len() != 1
                || visited.contains(&node_key(&next_node))
            {
                break;
            }
            visited.insert(node_key(&next_node));
            current = next_node;
            node_list.push(current.clone());
        }

        let mut result = node.clone();
        if node_list.len() > 1 {
            let joined = joined_node();
            {
                let mut joined_borrow = joined.borrow_mut();
                joined_borrow
                    .graph_part
                    .clone_from(&node.borrow().graph_part);
                joined_borrow.nodes.clone_from(&node_list);
                joined_borrow.next.clone_from(&current.borrow().next);
                for slot in &mut joined_borrow.next {
                    if same_node(slot, node) {
                        *slot = joined.clone();
                    }
                }
                joined_borrow.prev.clone_from(&node.borrow().prev);
                for slot in &mut joined_borrow.prev {
                    if same_node(slot, &current) {
                        *slot = joined.clone();
                    }
                }
            }
            Node::replace_prevs(node, &joined);
            Node::replace_nexts(&current, &joined);
            for member in &node_list {
                member.borrow_mut().parent_node = Some(joined.clone());
                Node::remove_from_graph(member);
            }
            result = joined;
            *num_joined += 1;
        }

        let nexts = result.borrow().next.clone();
        for next in &nexts {
            Self::join_nodes_node(next, visited, num_joined);
        }
        result
    }

    pub(crate) fn check_ifs(head_nodes: &mut [NodeRef]) -> bool {
        let mut visited: HashSet<NodeKey> = HashSet::new();
        let mut num_changed = 0i32;
        for head in head_nodes.iter_mut() {
            let new_head = Self::check_ifs_node(head, &mut visited, &mut num_changed);
            *head = new_head;
        }
        num_changed > 0
    }

    pub(crate) fn check_ifs_node(
        node: &NodeRef,
        visited: &mut HashSet<NodeKey>,
        num_ifs: &mut i32,
    ) -> NodeRef {
        if !visited.insert(node_key(node)) {
            return node.clone();
        }

        // Three Java shapes, ported in order. Helper closures
        // snapshot the needed edges under short borrows.
        let shape = Self::if_shape(node);
        if let Some((on_true, on_false, after)) = shape {
            let if_ref = if_node();
            if let Some(on_true_node) = &on_true {
                on_true_node.borrow_mut().parent_node = Some(if_ref.clone());
                Node::remove_from_graph(on_true_node);
            }
            if let Some(on_false_node) = &on_false {
                on_false_node.borrow_mut().parent_node = Some(if_ref.clone());
                Node::remove_from_graph(on_false_node);
            }
            {
                let mut if_borrow = if_ref.borrow_mut();
                if_borrow.on_true = on_true;
                if_borrow.on_false = on_false;
                if_borrow.graph_part.clone_from(&node.borrow().graph_part);
                if_borrow.prev.clone_from(&node.borrow().prev);
            }
            Node::replace_prevs(node, &if_ref);
            Node::remove_from_graph(node);
            if_ref.borrow_mut().next.push(after.clone());
            after.borrow_mut().prev.push(if_ref.clone());
            *num_ifs += 1;
            Self::check_ifs_node(&after, visited, num_ifs);
            return if_ref;
        }

        let nexts = node.borrow().next.clone();
        for next in &nexts {
            Self::check_ifs_node(next, visited, num_ifs);
        }
        node.clone()
    }

    /// Detects the three if shapes; returns `(onTrue, onFalse,
    /// after)` with the absent branch `None` (Java `null`).
    pub(crate) fn if_shape(node: &NodeRef) -> Option<(Option<NodeRef>, Option<NodeRef>, NodeRef)> {
        let nexts = node.borrow().next.clone();
        if nexts.len() != 2 {
            return None;
        }
        let first_next = nexts[0].clone();
        let second_next = nexts[1].clone();
        let (first_next_next, first_next_prev_len) = {
            let borrowed = first_next.borrow();
            (borrowed.next.clone(), borrowed.prev.len())
        };
        let (second_next_next, second_next_prev_len) = {
            let borrowed = second_next.borrow();
            (borrowed.next.clone(), borrowed.prev.len())
        };

        // Shape 1: if (a) { onTrue }
        if first_next_next.len() == 1
            && same_node(&first_next_next[0], &second_next)
            && first_next_prev_len == 1
        {
            return Some((Some(first_next), None, second_next));
        }
        // Shape 2: if (a) {} else { onFalse }
        if second_next_next.len() == 1
            && same_node(&second_next_next[0], &first_next)
            && second_next_prev_len == 1
        {
            return Some((None, Some(second_next), first_next));
        }
        // Shape 3: if/else both present, joining at `after`.
        if first_next_next.len() == 1
            && second_next_next.len() == 1
            && same_node(&first_next_next[0], &second_next_next[0])
            && first_next_prev_len == 1
            && second_next_prev_len == 1
        {
            return Some((
                Some(first_next),
                Some(second_next),
                first_next_next[0].clone(),
            ));
        }
        None
    }
}
