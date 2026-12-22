// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.EmptyCommand`.

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Empty command (Java `EmptyCommand`).
#[derive(Debug)]
pub struct EmptyCommand {
    base: TargetBase,
}

impl EmptyCommand {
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

impl EmptyCommand {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl EmptyCommand {
    /// Constructs an empty command (Java constructor: dialect only).
    #[must_use]
    pub fn new(dialect: Option<Rc<dyn GraphTargetDialect>>) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                None,
                None,
                crate::graph::graph_target_item::NOPRECEDENCE,
                None,
            ),
        }
    }
}

impl SimpleValue for EmptyCommand {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for EmptyCommand {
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
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::empty(crate::graph::item_tokens::shared_is_as3(
            self.base().dialect.as_deref(),
            local_data,
        ))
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
