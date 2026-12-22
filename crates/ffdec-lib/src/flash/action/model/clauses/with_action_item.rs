// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.WithActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: the scope-clearing during the
//! body print runs on a cloned `LocalData`; the
//! concrete-`ActionItem` scope constructor ports as the
//! empty-items form.

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};

/// With clause (Java `WithActionItem`).
#[derive(Debug)]
pub struct WithActionItem {
    action_item: ActionItemBase,
    /// Scope operand (Java `scope`).
    pub scope: crate::graph::item_arena::ItemId,
    /// Body items (Java `items`).
    pub items: Vec<ItemId>,
}

impl WithActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            scope: arena.copy_subtree(self.scope),
            items: self
                .items
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl WithActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            scope: self.scope,
            items: self.items.clone(),
        }
    }
}

impl WithActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        scope: crate::graph::item_arena::ItemId,
        items: Vec<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(instruction, line_start_ins, NOPRECEDENCE),
            scope,
            items,
        }
    }

    /// Constructs with an empty body (Java
    /// concrete-scope constructor form).
    #[must_use]
    pub fn new_empty(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        scope: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self::new(instruction, line_start_ins, scope, Vec::new())
    }
}

impl GraphTargetItem for WithActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.items {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut owned = local_data.clone();
        owned.as2_class_member_scope = None;
        let body_toks =
            crate::graph::graph_target_item::block_tokens_ids(&owned, &self.items, None)
                .render_as2();
        ItemTokens::literal_as2(&format!(
            "with({}) {body_toks}",
            crate::graph::item_arena::with_item(self.scope, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default()
        ))
    }

    fn needs_semicolon(&self) -> bool {
        false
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

impl ActionItem for WithActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for WithActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
