// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena storage for graph items (FLEX-396).
//!
//! Items are allocated once and referenced by `ItemId`
//! handles; slots are `Rc<Box<dyn GraphTargetItem>>` shared
//! COW-style across cloned arenas. Duplication is explicit:
//! `copy_subtree` (counted) or `share` (same id).

use std::cell::Cell;
use std::rc::Rc;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::target_base::cloned_items;
use crate::numconv::wrap_usize_u32;

pub use crate::graph::unit_arena::{
    UnitArenaGuard, current_arena, ensure_unit, ids_from_nodes, must_current_arena, open_unit,
};

mod sources;

pub use sources::{SourceArena, SourceBox, SourceId, SourceRc};

/// Handle into an [`ItemArena`] (per-arena insertion counter).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub u32);

impl ItemId {
    /// Raw counter value.
    #[must_use]
    pub fn raw(self) -> u32 {
        self.0
    }
}

pub type ItemRc = Rc<Box<dyn GraphTargetItem>>;

/// Owned boxed item (copy-on-write buffers held outside
/// slots, e.g. `SharedItem` spare).
pub type ItemBox = Box<dyn GraphTargetItem>;

/// Borrowed trait-object view of an item.
pub type DynItem<'a> = dyn GraphTargetItem + 'a;

/// Arena-copy budget (successor of `PRINT_CLONE_BUDGET`).
pub const ARENA_COPY_BUDGET: u64 = 2_000_000;

thread_local! {
    /// Arena items alive on this thread.
    static LIVE_ITEMS: Cell<u64> = const { Cell::new(0) };
    /// Items materialized by item copying on this thread
    /// (delta of the existing clone counter per copy).
    static COPIED_ITEMS: Cell<u64> = const { Cell::new(0) };
    /// `copy_subtree` (deep mapped copy) calls on this thread.
    static COPY_SUBTREE_CALLS: Cell<u64> = const { Cell::new(0) };
}

/// Arena items alive on this thread.
#[must_use]
pub fn live_items() -> u64 {
    LIVE_ITEMS.with(Cell::get)
}

/// Items materialized by copying on this thread.
#[must_use]
pub fn copied_items() -> u64 {
    COPIED_ITEMS.with(Cell::get)
}

/// Deep-copy (`copy_subtree`) calls on this thread.
#[must_use]
pub fn copy_subtree_calls() -> u64 {
    COPY_SUBTREE_CALLS.with(Cell::get)
}

fn add_live(delta: u64) {
    LIVE_ITEMS.with(|c| c.set(c.get().saturating_add(delta)));
}

fn sub_live(delta: u64) {
    LIVE_ITEMS.with(|c| c.set(c.get().saturating_sub(delta)));
}

fn count_copied(before: u64) {
    let delta = cloned_items().saturating_sub(before);
    COPIED_ITEMS.with(|c| c.set(c.get().saturating_add(delta)));
}

/// Store of target items for one decompile unit.
/// Invariant: an `ItemId` handed out by `alloc` names a
/// `Some` slot until `take_box`/`take_rc` removes it;
/// reads therefore panic only on use-after-take or a
/// stale/foreign id (caller bugs), never on live ids.
pub struct ItemArena {
    items: Vec<Option<ItemRc>>,
    nodes_created: u64,
}

impl ItemArena {
    /// Empty arena.
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            nodes_created: 0,
        }
    }

    /// Allocates an item, returning its handle.
    pub fn alloc(&mut self, item: Box<dyn GraphTargetItem>) -> ItemId {
        assert!(
            u32::try_from(self.items.len()).is_ok(),
            "arena item count exceeds u32::MAX"
        );
        #[allow(clippy::cast_possible_truncation, reason = "asserted above")]
        let id = ItemId(self.items.len() as u32);
        self.items.push(Some(Rc::new(item)));
        self.nodes_created += 1;
        add_live(1);
        id
    }

    /// Shared view.
    #[must_use]
    pub fn get(&self, id: ItemId) -> &dyn GraphTargetItem {
        &***self.items[wrap_usize_u32(id.raw())]
            .as_ref()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"))
    }

    /// Shared slot handle (cheap `Rc` bump).
    #[must_use]
    pub fn get_rc(&self, id: ItemId) -> ItemRc {
        self.items[wrap_usize_u32(id.raw())]
            .clone()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"))
    }

    /// Exclusive view (COW: shared slots uniquify first).
    pub fn get_mut(&mut self, id: ItemId) -> &mut dyn GraphTargetItem {
        let index = wrap_usize_u32(id.raw());
        if Rc::strong_count(self.slot(index)) != 1 || Rc::weak_count(self.slot(index)) != 0 {
            let copied_id = self.shallow_copy(id);
            let copied = self.take_box(copied_id);
            self.replace_slot(index, copied);
        }
        &mut **Rc::get_mut(self.slot_mut(index))
            .unwrap_or_else(|| panic!("{}", "arena slot uniquified above"))
    }

    /// Replaces the item at `id` in place (same handle).
    pub fn replace_in_place(&mut self, id: ItemId, item: Box<dyn GraphTargetItem>) {
        self.replace_slot(wrap_usize_u32(id.raw()), item);
    }

    /// Shares `src`'s slot handle into `dst` (no copy;
    /// Java reference assignment into the slot).
    pub fn share_into(&mut self, dst: ItemId, src: ItemId) {
        let rc = self.items[wrap_usize_u32(src.raw())]
            .clone()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"));
        let old = self.items[wrap_usize_u32(dst.raw())]
            .replace(rc)
            .unwrap_or_else(|| panic!("{}", "arena slot present"));
        if Rc::strong_count(&old) == 1 {
            sub_live(1);
        }
        add_live(1);
        self.nodes_created += 1;
    }

    fn slot(&self, index: usize) -> &ItemRc {
        self.items[index]
            .as_ref()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"))
    }

    fn slot_mut(&mut self, index: usize) -> &mut ItemRc {
        self.items[index]
            .as_mut()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"))
    }

    fn replace_slot(&mut self, index: usize, item: Box<dyn GraphTargetItem>) {
        let old = self.items[index]
            .replace(Rc::new(item))
            .unwrap_or_else(|| panic!("{}", "arena slot present"));
        if Rc::strong_count(&old) == 1 {
            sub_live(1);
        }
        add_live(1);
        self.nodes_created += 1;
    }

    /// Number of items in the store.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the store is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Total allocations since creation (monotonic).
    #[must_use]
    pub fn nodes_created(&self) -> u64 {
        self.nodes_created
    }

    /// Explicit share: same id, no copy.
    #[must_use]
    pub fn share(&self, id: ItemId) -> ItemId {
        id
    }

    /// Explicit subtree copy into a fresh id (counted):
    /// structural re-insert via `arena_deep_copy` (sub-item
    /// ids remapped through recursion here).
    pub fn copy_subtree(&mut self, id: ItemId) -> ItemId {
        COPY_SUBTREE_CALLS.with(|c| c.set(c.get().saturating_add(1)));
        let before = cloned_items();
        let rc = self.get_rc(id);
        let copied = rc.arena_deep_copy(self);
        count_copied(before);
        copied
    }

    /// Shallow top-node copy into a fresh id (counted;
    /// sub-item ids shared — the `clone_id`/`take_or_clone`
    /// and `get_mut` COW semantics).
    pub fn shallow_copy(&mut self, id: ItemId) -> ItemId {
        let before = cloned_items();
        let rc = self.get_rc(id);
        let copied = rc.arena_shallow_copy(self);
        count_copied(before);
        copied
    }

    /// Takes the item out of its slot; the id must not be reused.
    #[must_use]
    pub fn take_box(&mut self, id: ItemId) -> Box<dyn GraphTargetItem> {
        let index = wrap_usize_u32(id.raw());
        if Rc::strong_count(self.slot(index)) != 1 || Rc::weak_count(self.slot(index)) != 0 {
            // Shared slot: shallow-copy, then move the
            // fresh unique slot out (this id stays).
            let copied_id = self.shallow_copy(id);
            return self.take_box(copied_id);
        }
        let slot = self.items[index]
            .take()
            .unwrap_or_else(|| panic!("{}", "arena slot taken"));
        match Rc::try_unwrap(slot) {
            Ok(boxed) => {
                sub_live(1);
                boxed
            }
            Err(_) => unreachable!("slot uniquified above"),
        }
    }

    /// Owned deep copy for legacy `Box` output lists (counted).
    #[must_use]
    pub fn take_or_clone(&mut self, id: ItemId) -> Box<dyn GraphTargetItem> {
        let copied_id = self.shallow_copy(id);
        self.take_box(copied_id)
    }
}

impl Clone for ItemArena {
    /// Snapshot clone: shares slots (COW on write).
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
            nodes_created: self.nodes_created,
        }
    }
}

impl Default for ItemArena {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ItemArena {
    fn drop(&mut self) {
        for slot in self.items.iter().flatten() {
            if Rc::strong_count(slot) == 1 {
                sub_live(1);
            }
        }
    }
}

/// Allocates boxes into the current unit arena, returning ids.
#[must_use]
pub fn ids_from_boxes(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ItemId> {
    match current_arena() {
        Some(arena) => {
            let mut arena = arena.borrow_mut();
            boxes.into_iter().map(|b| arena.alloc(b)).collect()
        }
        None => Vec::new(),
    }
}

/// Allocates one box into the current unit arena.
#[must_use]
pub fn id_from_box(boxed: Box<dyn GraphTargetItem>) -> Option<ItemId> {
    current_arena().map(|arena| arena.borrow_mut().alloc(boxed))
}

/// Materializes owned boxes for arena ids (current unit arena).
#[must_use]
pub fn ids_to_boxes(ids: &[ItemId]) -> Vec<Box<dyn GraphTargetItem>> {
    match current_arena() {
        Some(arena) => {
            let mut arena = arena.borrow_mut();
            ids.iter().map(|id| arena.take_box(*id)).collect()
        }
        None => Vec::new(),
    }
}

/// Runs `f` on the item `id` resolves to in the current
/// unit arena (`None` without one). The slot resolves to
/// a shared handle first and the borrow drops before `f`
/// runs, so `f` may allocate into the arena.
pub fn with_item<R>(id: ItemId, f: impl FnOnce(&dyn GraphTargetItem) -> R) -> Option<R> {
    let rc = item_rc(id)?;
    Some(f(&**rc))
}

/// Mutable variant of [`with_item`] (COW on shared slots).
pub fn with_item_mut<R>(id: ItemId, f: impl FnOnce(&mut dyn GraphTargetItem) -> R) -> Option<R> {
    current_arena().map(|arena| f(arena.borrow_mut().get_mut(id)))
}

/// [`with_item`] for call sites inside a decompile unit.
/// Invariant: a unit arena is installed by the translate
/// entry points (`open_unit`/`ensure_unit`) before any
/// item allocated in it is read, and `id` was allocated
/// in that arena, so resolution cannot fail there.
pub fn must_with_item<R>(id: ItemId, f: impl FnOnce(&dyn GraphTargetItem) -> R) -> R {
    with_item(id, f).unwrap_or_else(|| panic!("{}", "unit arena installed"))
}

/// Shared slot handle for `id` in the current unit arena.
#[must_use]
pub fn item_rc(id: ItemId) -> Option<ItemRc> {
    current_arena().map(|arena| arena.borrow().get_rc(id))
}

/// Allocates into the current unit arena, opening a
/// leaked one when none is installed (standalone item
/// construction outside a decompile unit, e.g. tests;
/// production paths always run inside a unit).
#[must_use]
pub fn alloc_current(item: Box<dyn GraphTargetItem>) -> ItemId {
    let (arena, guard) = ensure_unit();
    if let Some(guard) = guard {
        std::mem::forget(guard);
    }
    arena.borrow_mut().alloc(item)
}

/// Shallow top-node copy of the item at `id` as a legacy
/// box (panics when no unit arena is installed).
#[must_use]
pub fn clone_id(id: ItemId) -> Box<dyn GraphTargetItem> {
    let arena = must_current_arena();
    let mut arena = arena.borrow_mut();
    let copied = arena.shallow_copy(id);
    arena.take_box(copied)
}
