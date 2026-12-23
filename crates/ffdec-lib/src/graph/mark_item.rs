// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.MarkItem`: a marker item
//! printed as a `// decompiler mark:<mark>` comment.

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Special item for marking a position (Java `MarkItem`).
#[derive(Debug)]
pub struct MarkItem {
    base: TargetBase,
    mark: String,
}

impl MarkItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            mark: self.mark.clone(),
        }
    }
}

impl MarkItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            mark: self.mark.clone(),
        }
    }
}

impl MarkItem {
    /// Constructs a mark item (Java constructor).
    pub fn new(mark: impl Into<String>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            mark: mark.into(),
        }
    }

    /// The mark string (Java `getMark()`).
    #[must_use]
    pub fn get_mark(&self) -> &str {
        &self.mark
    }
}

impl SimpleValue for MarkItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl MarkItem {}

impl MarkItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn is_empty() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
