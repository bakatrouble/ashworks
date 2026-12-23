// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.WithActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: the scope-clearing during the
//! body print runs on a cloned `LocalData`; the
//! concrete-`ActionItem` scope constructor ports as the
//! empty-items form.

use ash_ast::as2::ast::{
    Expr as As2Expr, Statement as As2Statement, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{LocalDataParts, RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};
use crate::graph::graph_target_item::semicoloned_tokens;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;

/// With clause (Java `WithActionItem`).
#[derive(Debug)]
pub struct WithActionItem {
    action_item: ActionItemBase,
    /// Scope operand (Java `scope`).
    pub scope: ItemId,
    /// Body items (Java `items`).
    pub items: Vec<ItemId>,
}

impl WithActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        scope: ItemId,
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
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        scope: ItemId,
    ) -> Self {
        Self::new(instruction, line_start_ins, scope, Vec::new())
    }
}

impl WithActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.items {
                visitor.visit(*id);
            }
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let mut owned = LocalDataParts {
            shared: shared.clone(),
            state: state.clone(),
        };
        owned.shared.as2_class_member_scope = None;
        let target = with_item(self.scope, |item| item.tokens(shared, state))
            .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2);
        let body_stmts: Vec<As2Statement> = self
            .items
            .iter()
            .map(|id| semicoloned_tokens(*id, &owned.shared, &owned.state).stmt_as2())
            .collect();
        let body = As2Spanned::block(body_stmts);
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::With {
                target,
                body: Box::new(body),
            },
        ))
    }

    pub(crate) fn needs_semicolon() -> bool {
        false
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
