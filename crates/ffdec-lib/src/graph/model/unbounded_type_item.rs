// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnboundedTypeItem`.
//!
//! Java extends `flash.abc.avm2.model.AVM2Item`; the AVM2Item
//! intermediate (identity for this item: `super(null, null,
//! NOPRECEDENCE)`) lands with the flash AVM2 slice, so this port
//! implements `GraphTargetItem` directly with the same state.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

/// Unbounded type (`*`) (Java `UnboundedTypeItem`).
#[derive(Debug)]
pub struct UnboundedTypeItem {
    base: TargetBase,
}

impl UnboundedTypeItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl UnboundedTypeItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl UnboundedTypeItem {
    /// Constructs the unbounded type (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
        }
    }

    /// The unbounded type as a boxed target item (Java
    /// `TypeItem.UNBOUNDED`).
    #[must_use]
    pub fn boxed() -> Box<dyn GraphTargetItem> {
        Box::new(Self::new())
    }
}

impl Default for UnboundedTypeItem {
    fn default() -> Self {
        Self::new()
    }
}

impl SimpleValue for UnboundedTypeItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl UnboundedTypeItem {
    #[expect(
        clippy::unused_self,
        reason = "constant token tree; shared dispatch shape"
    )]
    fn tokens_text(&self, local_data: &LocalData) -> String {
        let _ = local_data;
        "*".to_string()
    }
}

impl GraphTargetItem for UnboundedTypeItem {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::ItemTokens::shared(
            self.tokens_text(local_data),
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
        )
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self_id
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

impl std::fmt::Display for UnboundedTypeItem {
    /// Java `toString()` = `"*"`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("*")
    }
}
