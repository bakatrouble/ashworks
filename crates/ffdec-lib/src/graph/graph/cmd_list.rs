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
use crate::graph::graph_target_item::GraphTargetItem;

/// Shared marked command list (Java `List<GraphTargetItem>`
/// aliasing in `printGraph`).
pub type CmdList = Rc<RefCell<GraphPartMarkedArrayList<Box<dyn GraphTargetItem>>>>;

/// Constructs an empty shared command list (Java
/// `new GraphPartMarkedArrayList<>()`).
#[must_use]
pub fn cmd_list_new() -> CmdList {
    Rc::new(RefCell::new(GraphPartMarkedArrayList::new()))
}

/// Constructs a shared command list from plain items (Java
/// `new GraphPartMarkedArrayList` + addAll).
#[must_use]
pub fn cmd_list_from(items: Vec<Box<dyn GraphTargetItem>>) -> CmdList {
    let mut list = GraphPartMarkedArrayList::new();
    for item in items {
        list.add(item);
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
pub fn cmd_push(list: &CmdList, item: Box<dyn GraphTargetItem>) {
    list.borrow_mut().add(item);
}

/// Appends clones of another list's items (Java `addAll`: items
/// are shared in Java, cloned boxes here — crate-wide idiom).
pub fn cmd_extend(list: &CmdList, other: &CmdList) {
    let clones: Vec<Box<dyn GraphTargetItem>> = other
        .borrow()
        .items()
        .iter()
        .map(|item| item.clone_box())
        .collect();
    let mut borrowed = list.borrow_mut();
    for item in clones {
        borrowed.add(item);
    }
}

/// Appends plain items (Java `addAll` of a plain list).
pub fn cmd_extend_plain(list: &CmdList, items: Vec<Box<dyn GraphTargetItem>>) {
    let mut borrowed = list.borrow_mut();
    for item in items {
        borrowed.add(item);
    }
}

/// Cloned items snapshot (Java read-only iteration).
#[must_use]
pub fn cmd_snapshot(list: &CmdList) -> Vec<Box<dyn GraphTargetItem>> {
    list.borrow()
        .items()
        .iter()
        .map(|item| item.clone_box())
        .collect()
}

/// Takes all items out, leaving the list (and its marks) empty
/// (used when moving contents into an item field).
#[must_use]
pub fn cmd_take_items(list: &CmdList) -> Vec<Box<dyn GraphTargetItem>> {
    list.borrow_mut().take_all()
}

/// Last item clone, if any (Java `get(size()-1)`).
#[must_use]
pub fn cmd_last(list: &CmdList) -> Option<Box<dyn GraphTargetItem>> {
    list.borrow().items().last().map(|item| item.clone_box())
}

/// Pops the last item (Java `remove(size()-1)`).
#[must_use]
pub fn cmd_pop(list: &CmdList) -> Option<Box<dyn GraphTargetItem>> {
    let mut borrowed = list.borrow_mut();
    let len = borrowed.len();
    if len == 0 {
        None
    } else {
        Some(borrowed.remove_at(len - 1))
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
        && borrowed.items().first().is_some_and(|item| {
            item.as_any()
                .downcast_ref::<crate::graph::mark_item::MarkItem>()
                .is_some()
        })
}
