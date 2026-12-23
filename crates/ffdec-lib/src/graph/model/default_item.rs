// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.DefaultItem`:
//! default section of a switch statement.

use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Default section item (Java `DefaultItem`).
#[derive(Debug)]
pub struct DefaultItem {
    base: TargetBase,
}

impl DefaultItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl DefaultItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl DefaultItem {
    /// Constructs a default item (Java constructor: dialect only).
    #[must_use]
    pub fn new(dialect: Option<Rc<dyn GraphTargetDialect>>) -> Self {
        Self {
            base: TargetBase::new(dialect, None, None, NOPRECEDENCE, None),
        }
    }
}

impl SimpleValue for DefaultItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl DefaultItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }
    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn has_return_value() -> bool {
        true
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
