// SPDX-License-Identifier: LGPL-3.0-or-later
//! Print-phase statement list arena cell
//! (FLEX-282 step 7, design §3.3): the direct-IR
//! counterpart of the legacy shared `CmdList`
//! (`Rc<RefCell<GraphPartMarkedArrayList<Node>>>`).
//! Same aliasing semantics (shared cell, marks
//! tracked by the marked array list, contents
//! moved out on assembly leaving the cell empty);
//! element type is the IR statement instead of
//! the dual-carry node. Handler families flip
//! onto this cell one at a time (seam adapters
//! tracked in the design doc).

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::graph_part_marked_array_list::GraphPartMarkedArrayList;

use super::Stmt;

/// Shared marked statement list (Java
/// `List<GraphTargetItem>` parameters/results
/// that alias in `printGraph`).
pub type StmtList = Rc<RefCell<GraphPartMarkedArrayList<Stmt>>>;

/// Constructs an empty shared statement list.
#[must_use]
pub fn stmt_list_new() -> StmtList {
    Rc::new(RefCell::new(GraphPartMarkedArrayList::new()))
}

/// Constructs a shared statement list from plain
/// statements.
#[must_use]
pub fn stmt_list_from(stmts: Vec<Stmt>) -> StmtList {
    let mut list = GraphPartMarkedArrayList::new();
    for stmt in stmts {
        list.add(stmt);
    }
    Rc::new(RefCell::new(list))
}

/// Number of statements.
#[must_use]
pub fn sl_len(list: &StmtList) -> usize {
    list.borrow().len()
}

/// Whether the list is empty.
#[must_use]
pub fn sl_is_empty(list: &StmtList) -> bool {
    list.borrow().is_empty()
}

/// Appends a statement.
pub fn sl_push(list: &StmtList, stmt: Stmt) {
    list.borrow_mut().add(stmt);
}

/// Appends clones of another list's statements
/// (Java `addAll`: items are shared in Java;
/// statements clone cheaply over shared `Rc`
/// expressions).
pub fn sl_extend(list: &StmtList, other: &StmtList) {
    let clones: Vec<Stmt> = other.borrow().items().to_vec();
    let mut borrowed = list.borrow_mut();
    for stmt in clones {
        borrowed.add(stmt);
    }
}

/// Appends plain statements.
pub fn sl_extend_plain(list: &StmtList, stmts: Vec<Stmt>) {
    let mut borrowed = list.borrow_mut();
    for stmt in stmts {
        borrowed.add(stmt);
    }
}

/// Cloned statements snapshot (read-only
/// iteration).
#[must_use]
pub fn sl_snapshot(list: &StmtList) -> Vec<Stmt> {
    list.borrow().items().to_vec()
}

/// Takes all statements out, leaving the list
/// (and its marks) empty (used when moving
/// contents into a parent statement field).
#[must_use]
pub fn sl_take_items(list: &StmtList) -> Vec<Stmt> {
    list.borrow_mut().take_all()
}

/// Last statement clone, if any.
#[must_use]
pub fn sl_last(list: &StmtList) -> Option<Stmt> {
    list.borrow().items().last().cloned()
}

/// Pops the last statement.
#[must_use]
pub fn sl_pop(list: &StmtList) -> Option<Stmt> {
    let mut borrowed = list.borrow_mut();
    let len = borrowed.len();
    if len == 0 {
        None
    } else {
        Some(borrowed.remove_at(len - 1))
    }
}

/// Whether the list is empty per Java
/// `Graph.isEmpty(List)`: empty, or a single
/// mark (converted mark items render as
/// `// decompiler mark:` text statements).
#[must_use]
pub fn sl_is_empty_list(list: &StmtList) -> bool {
    let borrowed = list.borrow();
    if borrowed.is_empty() {
        return true;
    }
    borrowed.len() == 1
        && borrowed.items().first().is_some_and(
            |stmt| matches!(stmt, Stmt::Text(text, _) if text.starts_with("// decompiler mark:")),
        )
}
