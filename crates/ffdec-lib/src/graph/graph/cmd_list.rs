// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared command list for `printGraph` (split of `Graph.java`):
//! Java `List<GraphTargetItem>` parameters/results that alias
//! (the same list object is the stack's connected output, a
//! loop item's commands, and a partCodes entry) become
//! `Rc<RefCell<GraphPartMarkedArrayList<...>>>` cells here.
//!
//! Documented deviation: when such a cell's contents are moved
//! into an item field (`IfItem.on_true`, loop `commands`, …),
//! the cell is left empty; later partCodes label insertions
//! targeting the moved list therefore do not reach the tree
//! (Java would insert). Item fields stay owned `Vec`s, as in
//! the model slice.

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::graph_part_marked_array_list::GraphPartMarkedArrayList;
use crate::ir::node::{Node, NodeKind};

/// Shared marked command list (Java `List<GraphTargetItem>`
/// aliasing in `printGraph`).
pub type CmdList = Rc<RefCell<GraphPartMarkedArrayList<Node>>>;

/// Constructs an empty shared command list (Java
/// `new GraphPartMarkedArrayList<>()`).
#[must_use]
pub fn cmd_list_new() -> CmdList {
    Rc::new(RefCell::new(GraphPartMarkedArrayList::new()))
}

/// Constructs a shared command list from plain items (Java
/// `new GraphPartMarkedArrayList` + addAll).
#[must_use]
pub fn cmd_list_from(items: Vec<crate::graph::item_arena::ItemId>) -> CmdList {
    let mut list = GraphPartMarkedArrayList::new();
    for item in items {
        list.add(Node::from_legacy(crate::graph::item_arena::clone_id(item)));
    }
    Rc::new(RefCell::new(list))
}

/// Number of items (Java `size()`).
#[must_use]
pub fn cmd_len(list: &CmdList) -> usize {
    list.borrow().len()
}

/// Whether the list is empty (Java `isEmpty()`).
#[must_use]
pub fn cmd_is_empty(list: &CmdList) -> bool {
    list.borrow().is_empty()
}

/// Appends an item (Java `add`).
pub fn cmd_push(list: &CmdList, item: crate::graph::item_arena::ItemId) {
    list.borrow_mut()
        .add(Node::from_legacy(crate::graph::item_arena::clone_id(item)));
}

/// Appends clones of another list's items (Java `addAll`: items
/// are shared in Java, cloned boxes here — crate-wide idiom).
pub fn cmd_extend(list: &CmdList, other: &CmdList) {
    let clones: Vec<Node> = other.borrow().items().to_vec();
    let mut borrowed = list.borrow_mut();
    for item in clones {
        borrowed.add(item);
    }
}

/// Appends plain items (Java `addAll` of a plain list).
pub fn cmd_extend_plain(list: &CmdList, items: Vec<crate::graph::item_arena::ItemId>) {
    let mut borrowed = list.borrow_mut();
    for item in items {
        borrowed.add(Node::from_legacy(crate::graph::item_arena::clone_id(item)));
    }
}

/// Cloned items snapshot (Java read-only iteration).
#[must_use]
pub fn cmd_snapshot(list: &CmdList) -> Vec<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::ids_from_boxes(
        list.borrow()
            .items()
            .iter()
            .map(|item| item.clone_box())
            .collect(),
    )
}

/// Takes all storage nodes out (storage flip boundary).
#[must_use]
pub fn cmd_take_nodes(list: &CmdList) -> Vec<Node> {
    list.borrow_mut().take_all()
}

/// Takes all items out, leaving the list (and its marks) empty
/// (used when moving contents into an item field).
#[must_use]
pub fn cmd_take_items(list: &CmdList) -> Vec<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::ids_from_boxes(
        list.borrow_mut()
            .take_all()
            .into_iter()
            .map(Node::into_legacy)
            .collect(),
    )
}

/// Pops the last item (Java `remove(size()-1)`).
#[must_use]
pub fn cmd_pop(list: &CmdList) -> Option<crate::graph::item_arena::ItemId> {
    let mut borrowed = list.borrow_mut();
    let len = borrowed.len();
    if len == 0 {
        None
    } else {
        crate::graph::item_arena::id_from_box(borrowed.remove_at(len - 1).into_legacy())
    }
}

/// Whether the list is empty per Java `Graph.isEmpty(List)`:
/// empty, or a single `MarkItem`.
#[must_use]
pub fn cmd_is_empty_list(list: &CmdList) -> bool {
    let borrowed = list.borrow();
    if borrowed.is_empty() {
        return true;
    }
    borrowed.len() == 1
        && borrowed
            .items()
            .first()
            .is_some_and(|item| item.kind() == NodeKind::Mark)
}
