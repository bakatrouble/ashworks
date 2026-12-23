// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.TellTargetActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;

use ash_ast::as2::ast::StatementKind as As2StatementKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};
use crate::graph::graph_target_item::semicoloned_tokens;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::SourceId;

/// Tell target (Java `TellTargetActionItem`).
#[derive(Debug)]
pub struct TellTargetActionItem {
    action_item: ActionItemBase,
    /// Body items (Java `commands`).
    pub commands: Vec<ItemId>,
    /// Target operand (Java `target`).
    pub target: ItemId,
    /// Nested form (Java `nested`).
    pub nested: bool,
}

impl TellTargetActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            commands: self
                .commands
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            target: arena.copy_subtree(self.target),
            nested: self.nested,
        }
    }
}

impl TellTargetActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            commands: self.commands.clone(),
            target: self.target,
            nested: self.nested,
        }
    }
}

impl TellTargetActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        target: ItemId,
        commands: Vec<ItemId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            commands,
            target,
            nested: false,
        }
    }
}

impl GraphTargetItem for TellTargetActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(_arena) = current_arena() {
            visitor.visit(self.target);
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.commands {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let target_toks = match current_arena() {
            Some(arena) => arena
                .borrow()
                .get(self.target)
                .tokens(local_data)
                .render_as2(),
            None => String::new(),
        };
        let body_stmts: Vec<As2Spanned<As2StatementKind>> = match current_arena() {
            Some(_arena) => self
                .commands
                .iter()
                .map(|id| semicoloned_tokens(*id, local_data).stmt_as2())
                .collect(),
            None => Vec::new(),
        };
        let target_expr = ItemTokens::literal_as2(&target_toks).expr_as2();
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::TellTarget {
                target: target_expr,
                body: Box::new(As2Spanned::block(body_stmts)),
            },
        ))
    }

    fn needs_semicolon(&self) -> bool {
        false
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for TellTargetActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TellTargetActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for TellTargetActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        vec![self.commands.clone()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        vec![&mut self.commands]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        vec![&self.commands]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.commands)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.commands)
    }
}
