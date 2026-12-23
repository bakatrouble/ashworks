// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the literal-string command items
//! (`GotoFrame`, `GotoLabel`, `GetURL`, `SetTarget`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); string escaping reuses the port's
//! `escape_action_script_string` (Java
//! `Helper.escapeActionScriptString`).

mod copy_impl;
mod string_command_macro;

use std::any::Any;

pub(crate) use string_command_macro::string_command;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_arena::{ItemArena, ItemId};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
string_command!(
    GotoLabelActionItem,
    label,
    "gotoAndStop",
    "Goto label (Java `GotoLabelActionItem`)."
);
string_command!(
    SetTargetActionItem,
    target,
    "tellTarget",
    "Set target (Java `SetTargetActionItem`)."
);

/// Goto frame by index (Java `GotoFrameActionItem`).
#[derive(Debug)]
pub struct GotoFrameActionItem {
    action_item: ActionItemBase,
    /// Zero-based frame index (Java `frame`).
    pub frame: i32,
}

impl GotoFrameActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        frame: i32,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            frame,
        }
    }
}

impl GraphTargetItem for GotoFrameActionItem {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("gotoAndStop")),
                args: vec![As2Expr::integer(self.frame + 1)],
            },
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GotoFrameActionItem>()
            .is_some_and(|other_item| self.frame == other_item.frame)
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        self.item_equals(other)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GotoFrameActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GotoFrameActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Get URL with literal strings (Java
/// `GetURLActionItem`).
#[derive(Debug)]
pub struct GetURLActionItem {
    action_item: ActionItemBase,
    /// URL literal (Java `urlString`).
    pub url_string: String,
    /// Target literal (Java `targetString`).
    pub target_string: String,
}

impl GetURLActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        url_string: String,
        target_string: String,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            url_string,
            target_string,
        }
    }
}

impl GraphTargetItem for GetURLActionItem {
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

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let mut args = vec![As2Expr::string(self.url_string.clone())];
        if !self.target_string.is_empty() {
            args.push(As2Expr::string(self.target_string.clone()));
        }
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("getURL")),
                args,
            },
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_any().downcast_ref::<GetURLActionItem>() {
            Some(other_item) => {
                self.url_string == other_item.url_string
                    && self.target_string == other_item.target_string
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        self.item_equals(other)
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GetURLActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetURLActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
