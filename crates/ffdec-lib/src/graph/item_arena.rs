// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena storage for graph items (FLEX-396).
//!
//! Items are allocated once into an arena and referenced by
//! `ItemId` handles; containers hold ids instead of
//! `Box<dyn GraphTargetItem>` trees. Slots are
//! `Rc<Box<dyn GraphTargetItem>>`: cloned arenas (translate
//! stack snapshots) share slots until a write forces
//! copy-on-write (`get_mut` uniquifies on demand). Duplication
//! is explicit: `copy_subtree` (counted, budgetable) or `share`
//! (same id). `take_or_clone` materializes an owned `Box` for
//! legacy output lists during the migration.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::target_base::cloned_items;

/// Handle into an [`ItemArena`]. Cheap `Copy` by design (a
/// handle, not payload); ids are per-arena insertion counters,
/// so a fresh arena restarts at 0 and ids never leak across
/// decompile units.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub u32);

impl ItemId {
    /// Raw counter value.
    #[must_use]
    pub fn raw(self) -> u32 {
        self.0
    }
}

/// Handle into a [`SourceArena`]; see [`ItemId`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u32);

impl SourceId {
    /// Raw counter value.
    #[must_use]
    pub fn raw(self) -> u32 {
        self.0
    }
}

/// Shared slot handle for an arena item.
pub type ItemRc = Rc<Box<dyn GraphTargetItem>>;

/// Arena-copy budget: the successor of `PRINT_CLONE_BUDGET`
/// (2,000,000 cloned items). Same value; enforcement moves
/// here when `copy_subtree` replaces deep cloning (layer 5).
pub const ARENA_COPY_BUDGET: u64 = 2_000_000;

thread_local! {
    /// Arena items alive on this thread (insert adds 1,
    /// freeing the last Rc reference to a slot subtracts 1).
    static LIVE_ITEMS: Cell<u64> = const { Cell::new(0) };
    /// Items materialized by item copying on this thread
    /// (delta of the existing clone counter per copy).
    static COPIED_ITEMS: Cell<u64> = const { Cell::new(0) };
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
pub struct ItemArena {
    items: Vec<ItemRc>,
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
        self.items.push(Rc::new(item));
        self.nodes_created += 1;
        add_live(1);
        id
    }

    /// Shared view of an item.
    #[must_use]
    pub fn get(&self, id: ItemId) -> &dyn GraphTargetItem {
        &**self.items[id.raw() as usize]
    }

    /// Shared slot handle for an item (cheap `Rc` bump;
    /// lets callers read the item without holding a borrow
    /// of the arena).
    #[must_use]
    pub fn get_rc(&self, id: ItemId) -> ItemRc {
        self.items[id.raw() as usize].clone()
    }

    /// Exclusive view of an item. Copy-on-write: a slot shared
    /// with a cloned arena is uniquified by one counted deep
    /// copy first, preserving snapshot isolation.
    #[expect(clippy::expect_used, reason = "slot uniquified above")]
    pub fn get_mut(&mut self, id: ItemId) -> &mut dyn GraphTargetItem {
        let index = id.raw() as usize;
        if Rc::strong_count(&self.items[index]) != 1 || Rc::weak_count(&self.items[index]) != 0 {
            let copied = self.take_or_clone(id);
            self.replace_slot(index, copied);
        }
        &mut **Rc::get_mut(&mut self.items[index]).expect("arena slot uniquified above")
    }

    /// Replaces the item at `id` in place (same handle);
    /// counts as a newly created node.
    pub fn replace_in_place(&mut self, id: ItemId, item: Box<dyn GraphTargetItem>) {
        self.replace_slot(id.raw() as usize, item);
    }

    fn replace_slot(&mut self, index: usize, item: Box<dyn GraphTargetItem>) {
        let old = std::mem::replace(&mut self.items[index], Rc::new(item));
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

    /// Explicit share: the same id, no copy. The call site
    /// names the sharing instead of hiding it in a clone.
    #[must_use]
    pub fn share(&self, id: ItemId) -> ItemId {
        id
    }

    /// Explicit subtree copy: deep-copies the item into the
    /// arena under a fresh id (transitional `clone_box`; the
    /// counted `copied_items` delta feeds the copy budget).
    pub fn copy_subtree(&mut self, id: ItemId) -> ItemId {
        let copied = self.take_or_clone(id);
        self.alloc(copied)
    }

    /// Materializes an owned deep copy of an item for legacy
    /// `Box`-based output lists (counted like `copy_subtree`).
    #[must_use]
    pub fn take_or_clone(&self, id: ItemId) -> Box<dyn GraphTargetItem> {
        let before = cloned_items();
        let copied = self.get(id).clone_box();
        count_copied(before);
        copied
    }
}

impl Clone for ItemArena {
    /// Snapshot clone: shares every slot (`Rc` bump per item,
    /// no deep copy); writes uniquify per slot (COW).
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
        for slot in &self.items {
            if Rc::strong_count(slot) == 1 {
                sub_live(1);
            }
        }
    }
}

/// Store of source items for one decompile unit. Sources are
/// shared by id; there is no source copy operation (callers
/// share or re-read the instruction stream).
pub struct SourceArena {
    items: Vec<Box<dyn GraphSourceItem>>,
}

impl SourceArena {
    /// Empty arena.
    #[must_use]
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Allocates a source item, returning its handle.
    pub fn alloc(&mut self, item: Box<dyn GraphSourceItem>) -> SourceId {
        assert!(
            u32::try_from(self.items.len()).is_ok(),
            "arena item count exceeds u32::MAX"
        );
        #[allow(clippy::cast_possible_truncation, reason = "asserted above")]
        let id = SourceId(self.items.len() as u32);
        self.items.push(item);
        id
    }

    /// Shared view of a source item.
    #[must_use]
    pub fn get(&self, id: SourceId) -> &dyn GraphSourceItem {
        &*self.items[id.raw() as usize]
    }

    /// Exclusive view of a source item.
    pub fn get_mut(&mut self, id: SourceId) -> &mut dyn GraphSourceItem {
        &mut *self.items[id.raw() as usize]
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
}

impl Default for SourceArena {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    /// Unit arena current on this thread (one decompile
    /// unit; mirrors the second-pass context lifetime).
    static CURRENT_ARENA: RefCell<Option<Rc<RefCell<ItemArena>>>> =
        const { RefCell::new(None) };
}

/// The unit arena current on this thread, if any.
#[must_use]
pub(crate) fn current_arena() -> Option<Rc<RefCell<ItemArena>>> {
    CURRENT_ARENA.with(|current| current.borrow().clone())
}

/// Guard owning the installed unit arena; dropping it
/// closes the current arena (unit end).
pub(crate) struct UnitArenaGuard;

/// Opens a fresh unit arena and installs it as current.
/// Callers must check `current_arena() == None` first
/// (nested units share the outer arena).
pub(crate) fn open_unit() -> (Rc<RefCell<ItemArena>>, UnitArenaGuard) {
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
