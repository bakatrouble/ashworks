// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues.WhileNode`:
//! while-loop node with a `body` child.

use crate::graph::precontinues::node::{Node, NodeKind, NodeRef};

/// Constructs a while node (Java `new WhileNode()`).
#[must_use]
pub fn while_node() -> NodeRef {
    Node::with_kind(NodeKind::While)
}
