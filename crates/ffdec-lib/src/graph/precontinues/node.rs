// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.precontinues.Node`.
//!
//! The graph is cyclic and mutated in place, hence
//! `Rc<RefCell<Node>>` ([`NodeRef`]) with Java identity semantics:
//! equality by (kind, id) as in Java `equals` (`getClass()` + id),
//! hash `53`-based over id.

use crate::graph::graph_part::GraphPartRef;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, Ordering};

static CURRENT_ID: AtomicI32 = AtomicI32::new(0);

/// Shared precontinue node (Java `Node` reference).
pub type NodeRef = Rc<RefCell<Node>>;

/// Node kind (Java subclass discrimination).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// Plain node.
    Plain,
    /// If node (`IfNode`).
    If,
    /// While node (`WhileNode`).
    While,
    /// Do-while node (`DoWhileNode`).
    DoWhile,
    /// Joined node (`JoinedNode`).
    Joined,
}

impl NodeKind {
    /// Java class-name prefix used by `toString` overrides.
    #[must_use]
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Plain => "node",
            Self::If => "ifnode",
            Self::While => "whilenode",
            Self::DoWhile => "dowhilenode",
            Self::Joined => "joinnode",
        }
    }
}

/// Node in the precontinue graph (Java `Node` + subclass fields).
pub struct Node {
    /// Next nodes (Java `next`).
    pub next: Vec<NodeRef>,
    /// Previous nodes (Java `prev`).
    pub prev: Vec<NodeRef>,
    /// Graph part (Java `graphPart`).
    pub graph_part: Option<GraphPartRef>,
    /// Parent node (Java `parentNode`).
    pub parent_node: Option<NodeRef>,
    /// Kind tag (Java subclass).
    pub kind: NodeKind,
    /// On-true child (`IfNode.onTrue`).
    pub on_true: Option<NodeRef>,
    /// On-false child (`IfNode.onFalse`).
    pub on_false: Option<NodeRef>,
    /// Body child (`WhileNode.body` / `DoWhileNode.body`).
    pub body: Option<NodeRef>,
    /// Joined nodes (`JoinedNode.nodes`).
    pub nodes: Vec<NodeRef>,
    id: i32,
}

impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("next_len", &self.next.len())
            .field("prev_len", &self.prev.len())
            .finish_non_exhaustive()
    }
}

impl Node {
    /// Constructs a plain node (Java `Node()`; assigns the next id
    /// from the process-wide counter as Java's static does).
    #[must_use]
    pub fn new() -> NodeRef {
        Self::with_kind(NodeKind::Plain)
    }

    /// Constructs a node of the given kind.
    pub fn with_kind(kind: NodeKind) -> NodeRef {
        Rc::new(RefCell::new(Self {
            next: Vec::new(),
            prev: Vec::new(),
            graph_part: None,
            parent_node: None,
            kind,
            on_true: None,
            on_false: None,
            body: None,
            nodes: Vec::new(),
            id: CURRENT_ID.fetch_add(1, Ordering::SeqCst) + 1,
        }))
    }

    /// Node id (Java `getId()`).
    #[must_use]
    pub fn get_id(&self) -> i32 {
        self.id
    }

    /// Java `hashCode()`: `53 * 3 + id`.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        53 * 3 + self.id
    }

    /// Java `equals`: same class (kind) and id.
    #[must_use]
    pub fn node_eq(&self, other: &Node) -> bool {
        self.kind == other.kind && self.id == other.id
    }

    /// Java `toString()` (subclass prefix + `node<id>:<part>`).
    #[must_use]
    pub fn to_string_java(&self) -> String {
        let part = match &self.graph_part {
            Some(part) => part.borrow().to_string(),
            None => "null".to_string(),
        };
        format!("{}{}:{}", self.kind.prefix(), self.id, part)
    }
}

impl Default for Node {
    fn default() -> Self {
        Self {
            next: Vec::new(),
            prev: Vec::new(),
            graph_part: None,
            parent_node: None,
            kind: NodeKind::Plain,
            on_true: None,
            on_false: None,
            body: None,
            nodes: Vec::new(),
            id: 0,
        }
    }
}

impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_java())
    }
}

/// Whether `list` contains a node equal to `node` (Java
/// `List.contains` with `Node.equals`).
pub fn contains_node(list: &[NodeRef], node: &NodeRef) -> bool {
    let node_ref = node.borrow();
    list.iter()
        .any(|candidate| candidate.borrow().node_eq(&node_ref))
}

/// Whether two node refs are the same object (Java `==` checks in
/// the detector, which compare node references directly).
pub fn same_node(a: &NodeRef, b: &NodeRef) -> bool {
    Rc::ptr_eq(a, b)
}

impl Node {
    /// Replaces previous node references to this node with
    /// `new_node` (Java `replacePrevs`).
    pub fn replace_prevs(this: &NodeRef, new_node: &NodeRef) {
        let prevs = this.borrow().prev.clone();
        for prev in &prevs {
            let mut prev = prev.borrow_mut();
            for slot in &mut prev.next {
                if same_node(slot, this) {
                    *slot = new_node.clone();
                }
            }
        }
    }

    /// Replaces next node references to this node with `new_node`
    /// (Java `replaceNexts`).
    pub fn replace_nexts(this: &NodeRef, new_node: &NodeRef) {
        let nexts = this.borrow().next.clone();
        for next in &nexts {
            let mut next = next.borrow_mut();
            for slot in &mut next.prev {
                if same_node(slot, this) {
                    *slot = new_node.clone();
                }
            }
        }
    }

    /// Removes this node from the graph (Java `removeFromGraph`).
    pub fn remove_from_graph(this: &NodeRef) {
        let prevs = this.borrow().prev.clone();
        for prev in &prevs {
            prev.borrow_mut()
                .next
                .retain(|candidate| !same_node(candidate, this));
        }
        let nexts = this.borrow().next.clone();
        for next in &nexts {
            next.borrow_mut()
                .prev
                .retain(|candidate| !same_node(candidate, this));
        }
        let mut this_borrow = this.borrow_mut();
        this_borrow.next.clear();
        this_borrow.prev.clear();
    }
}
