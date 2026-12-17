// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues.IfNode`:
//! if-statement node with `onTrue`/`onFalse` children (fields live
//! on the shared `Node` struct; see `node.rs`).

use crate::graph::precontinues::node::{Node, NodeKind, NodeRef};

/// Constructs an if node (Java `new IfNode()`).
#[must_use]
pub fn if_node() -> NodeRef {
    Node::with_kind(NodeKind::If)
}
