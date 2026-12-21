// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arena-backed read/mutate accessors for
//! `TranslateStack` (split of `translate_stack::mod`):
//! item slots materialize as `ItemRc` handles; mutable
//! access goes through closures (arena borrows cannot
//! escape as references).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, ItemRc};
use crate::graph::model::pop_item::PopItem;
use crate::graph::translate_stack::TranslateStack;

impl TranslateStack {
    /// Fallback pop item as a fresh slot handle (Java
    /// `getPop()` shared instance cloned per peek during
    /// the arena transition).
    fn pop_rc(&mut self) -> ItemRc {
        let id = self
            .arena
            .borrow_mut()
            .alloc(Box::new(PopItem::fresh_for_stack()));
        self.arena.borrow().get_rc(id)
    }

    /// Item at bottom-based index (Java `get(int)`); with a path
    /// set, out-of-bounds returns the fallback pop item (Java
    /// behavior), without a path it returns `None` (Java would
    /// throw `ArrayIndexOutOfBoundsException`).
    #[must_use]
    pub fn get_rc(&mut self, index: usize) -> Option<ItemRc> {
        if self.path.is_some() && (index >= self.items.len()) {
            return Some(self.pop_rc());
        }
        self.items
            .get(index)
            .map(|id| self.arena.borrow().get_rc(*id))
    }

    /// Mutable item at bottom-based index, via closure
    /// (the arena borrow cannot escape as a reference).
    pub fn with_at_mut<R>(
        &mut self,
        index: usize,
        f: impl FnOnce(Option<&mut dyn GraphTargetItem>) -> R,
    ) -> R {
        match self.items.get(index).copied() {
            Some(id) => {
                let mut arena = self.arena.borrow_mut();
                f(Some(arena.get_mut(id)))
            }
            None => f(None),
        }
    }

    /// Top item (Java `peek()`); empty with a path set returns the
    /// fallback pop item.
    #[must_use]
    pub fn peek_rc(&mut self) -> Option<ItemRc> {
        if self.path.is_some() && self.items.is_empty() {
            return Some(self.pop_rc());
        }
        self.items.last().map(|id| self.arena.borrow().get_rc(*id))
    }

    /// Mutable top item, via closure (see `with_at_mut`).
    pub fn with_top_mut<R>(&mut self, f: impl FnOnce(Option<&mut dyn GraphTargetItem>) -> R) -> R {
        match self.items.last().copied() {
            Some(id) => {
                let mut arena = self.arena.borrow_mut();
                f(Some(arena.get_mut(id)))
            }
            None => f(None),
        }
    }

    /// Item `index` from the top as Java `peek(int)` computes it:
    /// `get(size - index)` (kept as written in Java, including its
    /// off-by-one relative to a purely top-relative reading).
    #[must_use]
    pub fn peek_from_top_rc(&mut self, index: usize) -> Option<ItemRc> {
        if self.path.is_some() && index > self.items.len() {
            return Some(self.pop_rc());
        }
        self.get_rc(self.items.len() - index)
    }

    /// Top item id without fallback mutation (see
    /// [`Self::peek_ref_rc`]).
    #[must_use]
    pub fn peek_id(&self) -> Option<ItemId> {
        self.items.last().copied()
    }

    /// Top item id, allocating the fallback pop item
    /// when empty with a path set (Java `peek()` shared
    /// instance, arena form); `None` when empty without
    /// a path.
    pub fn peek_id_or_alloc(&mut self) -> Option<ItemId> {
        if let Some(id) = self.items.last().copied() {
            return Some(id);
        }
        if self.path.is_some() {
            return Some(
                self.arena
                    .borrow_mut()
                    .alloc(Box::new(PopItem::fresh_for_stack())),
            );
        }
        None
    }

    /// Top item by id, resolved without holding the
    /// arena borrow across `f` (arena form of `peek()`).
    pub fn with_peek<R>(&mut self, f: impl FnOnce(&dyn GraphTargetItem, ItemId) -> R) -> Option<R> {
        let id = self.peek_id_or_alloc()?;
        let rc = self.arena.borrow().get_rc(id);
        Some(f(&**rc, id))
    }

    /// Item `index` from the top as an id (see
    /// [`Self::peek_from_top_ref_rc`]).
    #[must_use]
    pub fn peek_from_top_id(&self, index: usize) -> Option<ItemId> {
        let position = self.items.len().checked_sub(index)?;
        self.items.get(position).copied()
    }

    /// Top item without fallback mutation (Java `peek()`
    /// for `&TranslateStack` callers such as stack-count
    /// hooks; the fallback pop item's `getAsLong` is 0,
    /// so an empty stack reading as `None` is numerically
    /// identical for those callers).
    #[must_use]
    pub fn peek_ref_rc(&self) -> Option<ItemRc> {
        self.items.last().map(|id| self.arena.borrow().get_rc(*id))
    }

    /// `peek_from_top` without fallback mutation (see
    /// [`Self::peek_ref_rc`]); `None` when out of range.
    #[must_use]
    pub fn peek_from_top_ref_rc(&self, index: usize) -> Option<ItemRc> {
        let position = self.items.len().checked_sub(index)?;
        self.items
            .get(position)
            .map(|id| self.arena.borrow().get_rc(*id))
    }

    /// Sets a mark (Java `setMark`).
    pub fn set_mark(&mut self, name: impl Into<String>, value: Box<dyn GraphTargetItem>) {
        let id = self.arena.borrow_mut().alloc(value);
        self.marks.insert(name.into(), id);
    }

    /// Marked item id (arena form of [`Self::mark_rc`]).
    #[must_use]
    pub fn mark_id(&self, name: &str) -> Option<ItemId> {
        self.marks.get(name).copied()
    }

    /// Gets a mark (Java `getMark`).
    #[must_use]
    pub fn mark_rc(&self, name: &str) -> Option<ItemRc> {
        self.marks
            .get(name)
            .map(|id| self.arena.borrow().get_rc(*id))
    }

    /// Mutable marked item, via closure (Java `getMark`
    /// returns the live item; overrides mutate it, e.g.
    /// hiding a dup-caused setlocal value).
    pub fn with_mark_mut<R>(
        &mut self,
        name: &str,
        f: impl FnOnce(Option<&mut dyn GraphTargetItem>) -> R,
    ) -> R {
        match self.marks.get(name).copied() {
            Some(id) => {
                let mut arena = self.arena.borrow_mut();
                f(Some(arena.get_mut(id)))
            }
            None => f(None),
        }
    }
}

impl TranslateStack {
    /// Allocates a box into the unit arena, returning its
    /// id (for `Vec<ItemId>` output lists).
    pub fn alloc_item(&mut self, item: Box<dyn GraphTargetItem>) -> ItemId {
        self.arena.borrow_mut().alloc(item)
    }

    /// Deep-copies an item subtree in this stack's arena
    /// (Java clone semantics, arena explicit copy).
    pub fn copy_id(&mut self, id: ItemId) -> ItemId {
        self.arena.borrow_mut().copy_subtree(id)
    }
}

impl TranslateStack {
    /// Pushes an arena item by id (output-list round-trip;
    /// mirrors `push_impl` without re-allocating).
    pub fn push(&mut self, id: ItemId) {
        if !self.output_queue.is_empty() {
            self.finish_block_connected(false);
        }
        let (recorded, is_shared) = {
            let arena = self.arena.borrow();
            let item = arena.get(id);
            (item.base().recorded_ir.clone(), item.is_shared_carrier())
        };
        if self.connected_output.is_some() && !is_shared {
            let size = self.connected_output.as_ref().map_or(0, Vec::len);
            let pos = i32::try_from(self.prev_output_size + size).unwrap_or(i32::MAX);
            self.arena.borrow_mut().get_mut(id).base_mut().output_pos = pos;
        }
        self.heal_ir_alignment();
        self.ir_items.push(recorded);
        self.items.push(id);
    }
}
