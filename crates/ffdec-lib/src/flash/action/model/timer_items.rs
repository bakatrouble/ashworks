// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `GetTimeActionItem` and
//! `GetVersionActionItem` (`toSource` deferred).
//!
//! Documented deviation: `GetTime.getResult` is
//! nondeterministic upstream (`new
//! Random().nextInt(10000) + 1000`) — the port draws
//! from the same java.util.Random LCG port used by
//! `RandomNumberActionItem`. `spaceBeforeCallParenthesis`
//! dropped.

use std::any::Any;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::flash::action::model::random_number_action_item::RandomNumberActionItem;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;

/// Get timer (Java `GetTimeActionItem`).
#[derive(Debug)]
pub struct GetTimeActionItem {
    action_item: ActionItemBase,
}

impl GetTimeActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl GetTimeActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl GetTimeActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(instruction: Option<SourceId>, line_start_ins: Option<SourceId>) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
        }
    }
}

impl GraphTargetItem for GetTimeActionItem {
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
                name: Box::new(As2Expr::ident("getTimer")),
                args: Vec::new(),
            },
        ))
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: (double) new Random().nextInt(10000) + 1000.
        match RandomNumberActionItem::java_get_result(&EcmaValue::Number(10000.0)) {
            EcmaValue::Number(value) => Some(EcmaValue::Number(value + 1000.0)),
            other => Some(other),
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other.as_any().downcast_ref::<GetTimeActionItem>().is_some()
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        other.as_any().downcast_ref::<GetTimeActionItem>().is_some()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GetTimeActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetTimeActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Get version (Java `GetVersionActionItem`).
#[derive(Debug)]
pub struct GetVersionActionItem {
    action_item: ActionItemBase,
}

impl GetVersionActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl GetVersionActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl GetVersionActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(instruction: Option<SourceId>, line_start_ins: Option<SourceId>) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
        }
    }
}

impl GraphTargetItem for GetVersionActionItem {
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
                name: Box::new(As2Expr::ident("getVersion")),
                args: Vec::new(),
            },
        ))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetVersionActionItem>()
            .is_some()
    }

    fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetVersionActionItem>()
            .is_some()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GetVersionActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetVersionActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
