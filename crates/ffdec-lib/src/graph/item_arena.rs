// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena storage for graph items (FLEX-396 layer 0).
//!
//! One arena per decompile unit: items are allocated once and
//! referenced by `ItemId` handles; containers hold ids instead of
//! `Box<dyn GraphTargetItem>` trees. Duplication is explicit:
//! `copy_subtree` (counted, budgetable) or `share` (same id).
//! This layer is inert — no container uses it yet; the
//! completeness scan counts remaining `Box<dyn …>` trees.

use std::cell::Cell;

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

/// Arena-copy budget: the successor of `PRINT_CLONE_BUDGET`
/// (2,000,000 cloned items). Same value; enforcement moves
/// here when `copy_subtree` replaces deep cloning (layer 5).
pub const ARENA_COPY_BUDGET: u64 = 2_000_000;

thread_local! {
    /// Arena items alive on this thread (insert adds 1,
    /// arena drop subtracts its store length).
    static LIVE_ITEMS: Cell<u64> = const { Cell::new(0) };
    /// Items materialized by `copy_subtree` on this thread
    /// (delta of the existing clone counter per copy).
    static COPIED_ITEMS: Cell<u64> = const { Cell::new(0) };
}

/// Arena items alive on this thread.
#[must_use]
pub fn live_items() -> u64 {
    LIVE_ITEMS.with(Cell::get)
}

/// Items materialized by `copy_subtree` on this thread.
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

/// Store of target items for one decompile unit.
pub struct ItemArena {
    items: Vec<Box<dyn GraphTargetItem>>,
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
        self.items.push(item);
        self.nodes_created += 1;
        add_live(1);
        id
    }

    /// Shared view of an item.
    #[must_use]
    pub fn get(&self, id: ItemId) -> &dyn GraphTargetItem {
        &*self.items[id.raw() as usize]
    }

    /// Exclusive view of an item (short borrow; callers must
    /// not hold it across further arena calls).
    pub fn get_mut(&mut self, id: ItemId) -> &mut dyn GraphTargetItem {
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
        let before = cloned_items();
        let copied = self.items[id.raw() as usize].clone_box();
        let delta = cloned_items().saturating_sub(before);
        COPIED_ITEMS.with(|c| c.set(c.get().saturating_add(delta)));
        self.alloc(copied)
    }
}

impl Default for ItemArena {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ItemArena {
    fn drop(&mut self) {
        sub_live(self.items.len() as u64);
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
