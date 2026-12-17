// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPartQueue`.
//!
//! Java: `LinkedList<GraphPart>` plus a `currentLoop` field used
//! by `Graph` traversals. Rust: `VecDeque` wrapper with the same
//! field (`current_loop`).

use std::collections::VecDeque;

use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;

/// Queue of graph parts (Java `GraphPartQueue`).
#[derive(Debug, Default, Clone)]
pub struct GraphPartQueue {
    queue: VecDeque<GraphPartRef>,
    /// Current loop (Java `currentLoop`).
    pub current_loop: Option<LoopRef>,
}

impl GraphPartQueue {
    /// Constructs an empty queue (Java no-arg constructor).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a queue from a collection (Java
    /// `GraphPartQueue(Collection)`).
    pub fn from_parts(parts: impl IntoIterator<Item = GraphPartRef>) -> Self {
        Self {
            queue: parts.into_iter().collect(),
            current_loop: None,
        }
    }

    /// Appends at the back (Java `LinkedList.add`/`offer`).
    pub fn push_back(&mut self, part: GraphPartRef) {
        self.queue.push_back(part);
    }

    /// Removes and returns the front (Java `poll`/`remove`).
    pub fn pop_front(&mut self) -> Option<GraphPartRef> {
        self.queue.pop_front()
    }

    /// Front part without removal (Java `peek`).
    #[must_use]
    pub fn peek_front(&self) -> Option<&GraphPartRef> {
        self.queue.front()
    }

    /// Whether the queue is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Number of queued parts.
    #[must_use]
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Queued parts, front to back.
    #[must_use]
    pub fn parts(&self) -> &VecDeque<GraphPartRef> {
        &self.queue
    }

    /// Mutable queued parts.
    pub fn parts_mut(&mut self) -> &mut VecDeque<GraphPartRef> {
        &mut self.queue
    }

    /// Removes the first `(start, end)`-equal part (Java
    /// `LinkedList.remove(Object)`), returning whether present.
    pub fn remove_part(&mut self, part: &GraphPartRef) -> bool {
        use crate::graph::graph_part::part_eq;
        let Some(index) = self.queue.iter().position(|queued| part_eq(queued, part)) else {
            return false;
        };
        self.queue.remove(index);
        true
    }
}
