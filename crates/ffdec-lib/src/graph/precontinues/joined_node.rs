// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues.JoinedNode`:
//! a chain of single-successor nodes joined into one.

use crate::graph::precontinues::node::{Node, NodeKind, NodeRef};

/// Constructs a joined node (Java `new JoinedNode()`).
#[must_use]
pub fn joined_node() -> NodeRef {
    Node::with_kind(NodeKind::Joined)
}
