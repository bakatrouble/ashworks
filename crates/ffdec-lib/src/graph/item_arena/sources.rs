// SPDX-License-Identifier: LGPL-3.0-or-later
//! Source-arena store (split of `item_arena` for the
//! <400-line layout limit): `SourceId` handles and the
//! `SourceArena` holding shared `Rc<dyn GraphSourceItem>`
//! slots for one decompile unit.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

/// Handle into a [`SourceArena`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceId(pub u32);

impl SourceId {
    /// Raw counter value.
    #[must_use]
    pub fn raw(self) -> u32 {
        self.0
    }

    /// Delegates to the resolved source item (owned returns
    /// only; `source_as_any` stays call-site explicit
    /// because it returns a borrowed view).
    #[must_use]
    pub fn get_address(&self) -> i64 {
        crate::graph::unit_arena::must_source_rc(*self).get_address()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn is_jump(&self) -> bool {
        crate::graph::unit_arena::must_source_rc(*self).is_jump()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn is_branch(&self) -> bool {
        crate::graph::unit_arena::must_source_rc(*self).is_branch()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn is_exit(&self) -> bool {
        crate::graph::unit_arena::must_source_rc(*self).is_exit()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn is_ignored(&self) -> bool {
        crate::graph::unit_arena::must_source_rc(*self).is_ignored()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn container_window(&self) -> Option<(i64, Vec<i64>)> {
        crate::graph::unit_arena::must_source_rc(*self).container_window()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn get_bytes_length(&self) -> i32 {
        crate::graph::unit_arena::must_source_rc(*self).get_bytes_length()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn get_line(&self) -> i32 {
        crate::graph::unit_arena::must_source_rc(*self).get_line()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn get_file(&self) -> String {
        crate::graph::unit_arena::must_source_rc(*self).get_file()
    }

    /// Delegates to the resolved source item.
    #[must_use]
    pub fn get_branches(&self, code: &dyn crate::graph::graph_source::GraphSource) -> Vec<i32> {
        crate::graph::unit_arena::must_source_rc(*self).get_branches(code)
    }

    /// Delegates to the resolved source item.
    pub fn translate(
        &self,
        local_data: &mut dyn crate::flash::base_local_data::BaseLocalData,
        stack: &mut crate::graph::translate_stack::TranslateStack,
        output: &mut Vec<crate::graph::item_arena::ItemId>,
        static_operation: i32,
        path: &str,
    ) {
        crate::graph::unit_arena::must_source_rc(*self).translate(
            local_data,
            stack,
            output,
            static_operation,
            path,
        );
    }
}

/// Shared slot handle for a source item.
pub type SourceRc = Rc<dyn GraphSourceItem>;

/// Boxed source item awaiting arena allocation.
pub type SourceBox = Box<dyn GraphSourceItem>;

/// Store of source items for one decompile unit (shared by
/// id; slots keep the legacy `Rc` handles so existing
/// `Rc`-shared sources wrap without copying, and mutations
/// through interior mutability stay shared).
pub struct SourceArena {
    items: Vec<SourceRc>,
}

impl SourceArena {
    /// Empty arena.
    #[must_use]
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Stores a shared source handle, returning its id
    /// (no copy: the slot holds the caller's `Rc`).
    pub fn alloc(&mut self, item: SourceRc) -> SourceId {
        assert!(
            u32::try_from(self.items.len()).is_ok(),
            "arena item count exceeds u32::MAX"
        );
        #[allow(clippy::cast_possible_truncation, reason = "asserted above")]
        let id = SourceId(self.items.len() as u32);
        self.items.push(item);
        id
    }

    /// Allocates a boxed source item, returning its handle.
    pub fn alloc_box(&mut self, item: Box<dyn GraphSourceItem>) -> SourceId {
        self.alloc(Rc::from(item))
    }

    /// Shared view.
    #[must_use]
    pub fn get(&self, id: SourceId) -> &dyn GraphSourceItem {
        &*self.items[id.raw() as usize]
    }

    /// Shared slot handle.
    #[must_use]
    pub fn get_rc(&self, id: SourceId) -> SourceRc {
        self.items[id.raw() as usize].clone()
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
