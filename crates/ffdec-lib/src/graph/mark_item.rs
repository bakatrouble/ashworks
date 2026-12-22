// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.MarkItem`: a marker item
//! printed as a `// decompiler mark:<mark>` comment.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Special item for marking a position (Java `MarkItem`).
#[derive(Debug, Clone)]
pub struct MarkItem {
    base: TargetBase,
    mark: String,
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

impl GraphTargetItem for MarkItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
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

    fn is_empty(&self) -> bool {
        true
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
}
