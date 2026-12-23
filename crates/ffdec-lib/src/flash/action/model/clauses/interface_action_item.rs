// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.InterfaceActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `startClass`/`endClass` writer
//! hooks dropped (no plain-core equivalents).

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase, append_no_quotes_tokens};
use super::without_global;
use crate::graph::item_arena::ItemArena;
use crate::graph::unit_arena::must_rc;

/// Interface clause (Java `InterfaceActionItem`).
#[derive(Debug)]
pub struct InterfaceActionItem {
    action_item: ActionItemBase,
    /// Interface name item (Java `name`).
    pub name: ItemId,
    /// Super-interface items (Java `superInterfaces`).
    pub super_interfaces: Vec<ItemId>,
}

impl InterfaceActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: arena.copy_subtree(self.name),
            super_interfaces: self
                .super_interfaces
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl InterfaceActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name,
            super_interfaces: self.super_interfaces.clone(),
        }
    }
}

impl InterfaceActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(name: ItemId, super_interfaces: Vec<ItemId>) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            name,
            super_interfaces,
        }
    }
}

impl InterfaceActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.name);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.super_interfaces {
                visitor.visit(*id);
            }
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let name_toks = append_no_quotes_tokens(&must_rc(self.name), shared, state).render_as2();
        let extends = if self.super_interfaces.is_empty() {
            None
        } else {
            let items_toks: Vec<String> = self
                .super_interfaces
                .iter()
                .map(|id| {
                    let Some(arena) = current_arena() else {
                        return String::new();
                    };
                    let copy = arena.borrow_mut().copy_subtree(*id);
                    let stripped = without_global(copy);
                    append_no_quotes_tokens(&must_rc(stripped), shared, state).render_as2()
                })
                .collect();
            Some(As2Spanned::new(As2Span::default(), items_toks.join(", ")))
        };
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::Interface {
                name: As2Spanned::new(As2Span::default(), name_toks),
                extends,
                body: Vec::new(),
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

impl ActionItem for InterfaceActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InterfaceActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
