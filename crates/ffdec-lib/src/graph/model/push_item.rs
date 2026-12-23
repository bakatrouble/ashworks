// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.PushItem`: push item
//! on the stack. The pushed value lives in `TargetBase.value`
//! (Java `super(..., value)`), with dialect/src/precedence copied
//! from it (Java constructor).

use std::any::Any;

use ash_ast::as2::ast::Expr as As2Expr;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::must_rc;

/// Push item (Java `PushItem`).
#[derive(Debug)]
pub struct PushItem {
    base: TargetBase,
    /// As comment (Java `asComment`).
    pub as_comment: bool,
    /// Comment text (Java `comment`).
    pub comment: Option<String>,
}

impl PushItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            as_comment: self.as_comment,
            comment: self.comment.clone(),
        }
    }
}

impl PushItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            as_comment: self.as_comment,
            comment: self.comment.clone(),
        }
    }
}

impl PushItem {
    /// Constructs a push item over `value` (Java constructor).
    #[must_use]
    pub fn new(value: ItemId) -> Self {
        let mut base = must_rc(value).base().clone_without_value();
        base.value = Some(value);
        Self {
            base,
            as_comment: false,
            comment: None,
        }
    }

    /// The pushed value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<ItemId> {
        self.base.value
    }
}

impl SimpleValue for PushItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for PushItem {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let as3 = shared_is_as3(self.base().dialect.as_deref(), local_data);
        // Java: value.appendTry(localData) in both branches.
        let value = self.value().and_then(|value_id| {
            with_item(value_id, |value| {
                value.tokens_try_with(value_id, local_data, "", false)
            })
        });
        match (as3, value) {
            (true, Some(tokens)) if self.as_comment => ItemTokens::as3_expr(tokens.expr_as3()),
            (true, Some(tokens)) => {
                ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
                    name: "§§push".to_string(),
                    args: vec![tokens.expr_as3()],
                }))
            }
            (true, None) if self.as_comment => ItemTokens::empty(true),
            (true, None) => ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
                name: "§§push".to_string(),
                args: Vec::new(),
            })),
            (false, Some(tokens)) if self.as_comment => ItemTokens::as2_expr(tokens.expr_as2()),
            (false, Some(tokens)) => {
                ItemTokens::as2_expr(As2Expr::pseudo_call("§§push", vec![tokens.expr_as2()]))
            }
            (false, None) if self.as_comment => ItemTokens::empty(false),
            (false, None) => ItemTokens::as2_expr(As2Expr::pseudo_call("§§push", Vec::new())),
        }
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |v| v.get_not_coerced(__value_id)).unwrap_or(self_id)
            },
        )
    }

    fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |v| v.get_not_coerced_no_dup(__value_id)).unwrap_or(self_id)
            },
        )
    }

    fn get_through_register(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |v| v.get_through_register(__value_id)).unwrap_or(self_id)
            },
        )
    }

    fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |v| v.get_through_duplicate(__value_id)).unwrap_or(self_id)
            },
        )
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        // Java equals: value equality under Objects.equals.
        match other.as_any().downcast_ref::<PushItem>() {
            Some(other_push) => match (self.value().and_then(item_rc), other_push.value()) {
                (Some(a), Some(b)) => a.item_equals(&must_rc(b)),
                (None, None) => true,
                _ => false,
            },
            None => false,
        }
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

/// Java `hashCode()` = 3.
#[must_use]
pub fn java_hash_code() -> i32 {
    3
}
