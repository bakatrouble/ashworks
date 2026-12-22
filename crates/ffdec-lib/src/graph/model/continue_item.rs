// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ContinueItem`.
//! `label_required` mutation via `Cell<bool>` (see `BreakItem`).

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Continue statement (Java `ContinueItem`).
#[derive(Debug)]
pub struct ContinueItem {
    base: TargetBase,
    /// Loop id (Java `loopId`).
    pub loop_id: i64,
    label_required: Cell<bool>,
}

impl ContinueItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            loop_id: self.loop_id,
            label_required: self.label_required.clone(),
        }
    }
}

impl ContinueItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            loop_id: self.loop_id,
            label_required: self.label_required.clone(),
        }
    }
}

impl ContinueItem {
    /// Constructs a continue item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_id: i64,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            loop_id,
            label_required: Cell::new(false),
        }
    }

    /// Whether a label is required (Java `labelRequired`).
    pub fn label_required(&self) -> bool {
        self.label_required.get()
    }
}

impl SimpleValue for ContinueItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl ContinueItem {}

impl GraphTargetItem for ContinueItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
