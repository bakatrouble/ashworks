// SPDX-License-Identifier: LGPL-3.0-or-later
//! Thread-local current unit arena (split from
//! `item_arena` for the layout limit): one arena
//! per decompile unit, installed by the root
//! `TranslateStack::new` and closed by
//! [`UnitArenaGuard`].

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::item_arena::ItemArena;

thread_local! {
    /// Unit arena current on this thread (one decompile
    /// unit; mirrors the second-pass context lifetime).
    static CURRENT_ARENA: RefCell<Option<Rc<RefCell<ItemArena>>>> =
        const { RefCell::new(None) };
}

/// The unit arena current on this thread, if any.
#[must_use]
pub fn current_arena() -> Option<Rc<RefCell<ItemArena>>> {
    CURRENT_ARENA.with(|current| current.borrow().clone())
}

/// Guard owning the installed unit arena; dropping it
/// closes the current arena (unit end).
pub struct UnitArenaGuard;

/// Opens a fresh unit arena and installs it as current.
/// Callers must check `current_arena() == None` first
/// (nested units share the outer arena).
#[must_use]
pub fn open_unit() -> (Rc<RefCell<ItemArena>>, UnitArenaGuard) {
    let arena = Rc::new(RefCell::new(ItemArena::new()));
    CURRENT_ARENA.with(|current| {
        *current.borrow_mut() = Some(arena.clone());
    });
    (arena, UnitArenaGuard)
}

impl Drop for UnitArenaGuard {
    fn drop(&mut self) {
        CURRENT_ARENA.with(|current| {
            *current.borrow_mut() = None;
        });
    }
}

/// Current unit arena, installing a fresh one when absent
/// (guard returned for the caller's conversion scope).
#[must_use]
pub fn ensure_unit() -> (Rc<RefCell<ItemArena>>, Option<UnitArenaGuard>) {
    if let Some(arena) = current_arena() {
        return (arena, None);
    }
    let (arena, guard) = open_unit();
    (arena, Some(guard))
}

/// Allocates legacy boxes from IR nodes into the
/// current unit arena, returning ids.
#[must_use]
pub fn ids_from_nodes(nodes: Vec<crate::ir::node::Node>) -> Vec<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::ids_from_boxes(
        nodes
            .into_iter()
            .map(crate::ir::node::Node::into_legacy)
            .collect(),
    )
}

/// Resolves `id` in the current unit arena (panics when
/// no unit arena is installed).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "operands resolve in the installed unit arena"
)]
pub fn must_rc(id: crate::graph::item_arena::ItemId) -> crate::graph::item_arena::ItemRc {
    crate::graph::item_arena::item_rc(id).expect("unit arena installed")
}
