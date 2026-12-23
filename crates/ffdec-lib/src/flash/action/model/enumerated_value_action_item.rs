// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.EnumeratedValueActionItem`
//! (the synthetic loop-variable placeholder pushed by
//! `ActionEnumerate`; `toSource` deferred with
//! `ActionSourceGenerator`).

use std::any::Any;

use ash_ast::as2::ast::ExprKind as As2ExprKind;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;

/// Enumerated value placeholder (Java
/// `EnumeratedValueActionItem`).
#[derive(Debug)]
pub struct EnumeratedValueActionItem {
    action_item: ActionItemBase,
}

impl EnumeratedValueActionItem {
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

impl EnumeratedValueActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl EnumeratedValueActionItem {
    /// Constructs the item (Java constructor:
    /// `super(null, null, PRECEDENCE_PRIMARY)`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, PRECEDENCE_PRIMARY),
        }
    }
}

impl Default for EnumeratedValueActionItem {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphTargetItem for EnumeratedValueActionItem {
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
            As2ExprKind::PseudoCall {
                name: "§§enumeration".to_string(),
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
            .downcast_ref::<EnumeratedValueActionItem>()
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

impl ActionItem for EnumeratedValueActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for EnumeratedValueActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
