// SPDX-License-Identifier: LGPL-3.0-or-later
//! Thread-local current unit arena (split from
//! `item_arena` for the layout limit): one arena
//! per decompile unit, installed by the root
//! `TranslateStack::new` and closed by
//! [`UnitArenaGuard`].

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::item_arena::{ItemArena, SourceArena};

thread_local! {
    /// Unit arena current on this thread (one decompile
    /// unit; mirrors the second-pass context lifetime).
    static CURRENT_ARENA: RefCell<Option<Rc<RefCell<ItemArena>>>> =
        const { RefCell::new(None) };
    /// Source arena paired with the current unit arena
    /// (same install/uninstall lifetime).
    static CURRENT_SOURCE_ARENA: RefCell<Option<Rc<RefCell<SourceArena>>>> =
        const { RefCell::new(None) };
}

/// The unit arena current on this thread, if any.
#[must_use]
pub fn current_arena() -> Option<Rc<RefCell<ItemArena>>> {
    CURRENT_ARENA.with(|current| current.borrow().clone())
}

/// The source arena current on this thread, if any.
#[must_use]
pub fn current_source_arena() -> Option<Rc<RefCell<SourceArena>>> {
    CURRENT_SOURCE_ARENA.with(|current| current.borrow().clone())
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
    let source_arena = Rc::new(RefCell::new(SourceArena::new()));
    CURRENT_SOURCE_ARENA.with(|current| {
        *current.borrow_mut() = Some(source_arena);
    });
    (arena, UnitArenaGuard)
}

impl Drop for UnitArenaGuard {
    fn drop(&mut self) {
        CURRENT_ARENA.with(|current| {
            *current.borrow_mut() = None;
        });
        CURRENT_SOURCE_ARENA.with(|current| {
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

/// Stores a shared source handle in the current source
/// arena (opening a leaked unit when none is installed,
/// mirroring `alloc_current`), returning its id.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "source arena just installed by open_unit above"
)]
pub fn alloc_source_current(
    item: crate::graph::item_arena::SourceRc,
) -> crate::graph::item_arena::SourceId {
    if current_source_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
    let source_arena = current_source_arena().expect("source arena just installed");
    source_arena.borrow_mut().alloc(item)
}

/// Stores a boxed source item in the current source arena,
/// returning its id.
#[must_use]
pub fn alloc_source_box_current(
    item: Box<dyn crate::graph::graph_source_item::GraphSourceItem>,
) -> crate::graph::item_arena::SourceId {
    alloc_source_current(std::rc::Rc::from(item))
}

/// Resolves `id` in the current source arena (panics when
/// no source arena is installed).
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "sources resolve in the installed unit arena"
)]
pub fn must_source_rc(
    id: crate::graph::item_arena::SourceId,
) -> crate::graph::item_arena::SourceRc {
    current_source_arena()
        .expect("unit arena installed")
        .borrow()
        .get_rc(id)
}
