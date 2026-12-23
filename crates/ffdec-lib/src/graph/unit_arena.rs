// SPDX-License-Identifier: LGPL-3.0-or-later
//! Thread-local current unit arena (split from
//! `item_arena` for the layout limit): one arena
//! per decompile unit, installed by the root
//! `TranslateStack::new` and closed by
//! [`UnitArenaGuard`].

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::ir::node::Node;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceBox;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::SourceRc;
use crate::graph::item_arena::item_rc;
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

/// Current unit arena for call sites inside a decompile
/// unit. Invariant: translate entry points install a
/// unit (`open_unit`/`ensure_unit`) before any item
/// allocated in it is read.
#[must_use]
pub fn must_current_arena() -> Rc<RefCell<ItemArena>> {
    current_arena().unwrap_or_else(|| panic!("{}", "unit arena installed"))
}

/// Guard owning the installed unit arena; dropping it
/// closes the current arena (unit end).
pub struct UnitArenaGuard;

/// Opens a fresh unit arena and installs it as current.
/// Callers must check `current_arena() == None` first
/// (nested units share the outer arena).
#[must_use]
pub fn open_unit() -> (Rc<RefCell<ItemArena>>, UnitArenaGuard) {
    let (arena, _source_arena, guard) = install_unit();
    (arena, guard)
}

/// Installs a fresh unit (item + source arenas) and
/// returns both handles; see [`open_unit`].
#[must_use]
fn install_unit() -> (
    Rc<RefCell<ItemArena>>,
    Rc<RefCell<SourceArena>>,
    UnitArenaGuard,
) {
    let arena = Rc::new(RefCell::new(ItemArena::new()));
    CURRENT_ARENA.with(|current| {
        *current.borrow_mut() = Some(arena.clone());
    });
    let source_arena = Rc::new(RefCell::new(SourceArena::new()));
    CURRENT_SOURCE_ARENA.with(|current| {
        *current.borrow_mut() = Some(source_arena.clone());
    });
    (arena, source_arena, UnitArenaGuard)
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
pub fn ids_from_nodes(nodes: Vec<Node>) -> Vec<ItemId> {
    nodes.into_iter().map(Node::into_id).collect()
}

/// Resolves `id` in the current unit arena (panics when
/// no unit arena is installed).
#[must_use]
pub fn must_rc(id: ItemId) -> ItemRc {
    item_rc(id).unwrap_or_else(|| panic!("{}", "unit arena installed"))
}

/// Stores a shared source handle in the current source
/// arena (opening a leaked unit when none is installed,
/// mirroring `alloc_current`), returning its id.
#[must_use]
pub fn alloc_source_current(item: SourceRc) -> SourceId {
    let source_arena = if let Some(arena) = current_source_arena() {
        arena
    } else {
        let (_arena, source_arena, guard) = install_unit();
        std::mem::forget(guard);
        source_arena
    };
    source_arena.borrow_mut().alloc(item)
}

/// Stores a boxed source item in the current source arena,
/// returning its id.
#[must_use]
pub fn alloc_source_box_current(item: SourceBox) -> SourceId {
    alloc_source_current(Rc::from(item))
}

/// Current source arena for call sites inside a
/// decompile unit (installed together with the item
/// arena by the translate entry points).
#[must_use]
pub fn must_current_source_arena() -> Rc<RefCell<SourceArena>> {
    current_source_arena().unwrap_or_else(|| panic!("{}", "unit arena installed"))
}

/// Resolves `id` in the current source arena (panics when
/// no source arena is installed).
#[must_use]
pub fn must_source_rc(id: SourceId) -> SourceRc {
    must_current_source_arena().borrow().get_rc(id)
}
