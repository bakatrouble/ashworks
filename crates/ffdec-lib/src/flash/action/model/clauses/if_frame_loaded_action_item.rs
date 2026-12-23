// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.IfFrameLoadedActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;

use ash_ast::as2::ast::{
    Expr as As2Expr, Statement as As2Statement, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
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
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// If frame loaded (Java `IfFrameLoadedActionItem`).
#[derive(Debug)]
pub struct IfFrameLoadedActionItem {
    action_item: ActionItemBase,
    actions: Vec<ItemId>,
    frame: ItemId,
}

impl IfFrameLoadedActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            actions: self
                .actions
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            frame: arena.copy_subtree(self.frame),
        }
    }
}

impl IfFrameLoadedActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            actions: self.actions.clone(),
            frame: self.frame,
        }
    }
}

impl IfFrameLoadedActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        frame: ItemId,
        actions: Vec<ItemId>,
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(instruction, line_start_ins, NOPRECEDENCE),
            actions,
            frame,
        }
    }

    /// Frame operand (Java `getFrame`).
    #[must_use]
    pub fn get_frame(&self) -> ItemRc {
        must_rc(self.frame)
    }

    /// Frame operand id (Java `getFrame` by arena handle).
    #[must_use]
    pub fn frame_id(&self) -> ItemId {
        self.frame
    }

    /// Body actions (Java `getActions`).
    #[must_use]
    pub fn get_actions(&self) -> &[ItemId] {
        &self.actions
    }
}

impl GraphTargetItem for IfFrameLoadedActionItem {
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
        visitor.visit(self.frame);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.actions {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let frame_expr = with_item(self.frame, |item| item.tokens(local_data))
            .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2);
        let body = match current_arena() {
            Some(_arena) => {
                let stmts: Vec<As2Statement> = self
                    .actions
                    .iter()
                    .map(|id| semicoloned_tokens(*id, local_data).stmt_as2())
                    .collect();
                As2Spanned::block(stmts)
            }
            None => As2Spanned::block(Vec::new()),
        };
        ItemTokens::as2_stmt(As2Spanned::new(
            As2Span::default(),
            As2StatementKind::WaitForFrame {
                frame: frame_expr,
                scene: None,
                if_loaded: Box::new(body),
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

impl ActionItem for IfFrameLoadedActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for IfFrameLoadedActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for IfFrameLoadedActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        vec![self.actions.clone()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        vec![&mut self.actions]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        vec![&self.actions]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.actions)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.actions)
    }
}
