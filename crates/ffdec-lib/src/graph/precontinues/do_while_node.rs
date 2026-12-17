// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues.DoWhileNode`:
//! do-while-loop node with a `body` child.

use crate::graph::precontinues::node::{Node, NodeKind, NodeRef};

/// Constructs a do-while node (Java `new DoWhileNode()`).
#[must_use]
pub fn do_while_node() -> NodeRef {
    Node::with_kind(NodeKind::DoWhile)
}
