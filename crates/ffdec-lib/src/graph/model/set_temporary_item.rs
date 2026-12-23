// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.SetTemporaryItem`: set temporary item.

use std::rc::Rc;

use ash_ast::as2::ast::{BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{AssignOp, Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::PRECEDENCE_ASSIGNMENT;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::has_temp_index::unwrap_temp_chain;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Whether the suffix is shown when printing (Java
/// `SHOW_SUFFIX = false`).
const SHOW_SUFFIX: bool = false;

/// SetTemporaryItem (Java `SetTemporaryItem`).
#[derive(Debug)]
pub struct SetTemporaryItem {
    base: TargetBase,
    /// Temporary index (Java `tempIndex`).
    pub temp_index: i32,
    /// Declaration (Java `declaration`).
    pub declaration: bool,
    /// Reference count (Java `refCount`).
    pub ref_count: i32,
    suffix: String,
}

impl SetTemporaryItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
            declaration: self.declaration,
            ref_count: self.ref_count,
            suffix: self.suffix.clone(),
        }
    }
}

impl SetTemporaryItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
            declaration: self.declaration,
            ref_count: self.ref_count,
            suffix: self.suffix.clone(),
        }
    }
}

impl SetTemporaryItem {
    /// Constructs the item (Java constructor; value stored in the
    /// base `value` field as in Java `super(..., value)`).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
        temp_index: i32,
        suffix: impl Into<String>,
        ref_count: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            temp_index,
            declaration: false,
            ref_count,
            suffix: suffix.into(),
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<ItemId> {
        self.base.value
    }

    /// Suffix (Java `getSuffix()`).
    #[must_use]
    pub fn suffix(&self) -> &str {
        &self.suffix
    }
}

impl HasTempIndex for SetTemporaryItem {
    fn get_temp_index(&self) -> i32 {
        self.temp_index
    }
}

impl SimpleValue for SetTemporaryItem {
    fn is_simple_value(&self) -> bool {
        // Java: value is SimpleValue && value.isSimpleValue()
        self.value().is_some_and(|__value_id| {
            with_item(__value_id, SimpleValue::is_simple_value).unwrap_or(false)
        })
    }
}

impl SetTemporaryItem {
    fn tokens_fragment(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let as3 = shared_is_as3(self.base().dialect.as_deref(), shared, state);
        if let Some(value) = self.value() {
            let val = unwrap_temp_chain(value, self.temp_index);
            if self.declaration {
                if let Some(dialect) = &self.base.dialect {
                    let suffix = if SHOW_SUFFIX { self.suffix() } else { "" };
                    return dialect.temporary_declaration_tokens(
                        shared,
                        state,
                        suffix,
                        self.temp_index,
                        val,
                    );
                }
                return ItemTokens::empty(as3);
            }
        }
        let suffix = if SHOW_SUFFIX { self.suffix() } else { "" };
        let name = format!("_temp{suffix}_{}", self.temp_index);
        let value = self.value().and_then(|value_id| {
            with_item(value_id, |value| {
                value.tokens_try_with(value_id, shared, state, "", false)
            })
        });
        if as3 {
            let value_expr = value.map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Assign {
                op: AssignOp::Eq,
                target: Box::new(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name)))),
                value: Box::new(value_expr),
            }))
        } else {
            let value_expr =
                value.map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2);
            ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::BinaryOperator(
                    BinaryOperator::Assign,
                    Box::new(As2Expr::ident(name)),
                    Box::new(value_expr),
                ),
            ))
        }
    }
}

impl SetTemporaryItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.tokens_fragment(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::is_compile_time,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::is_variable_computed,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::has_side_effect,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        self.value().and_then(|__value_id| {
            with_item(__value_id, super::super::item_enum::GraphItem::get_result)
                .unwrap_or_default()
        })
    }

    pub(crate) fn return_type(&self, _self_id: ItemId) -> ItemId {
        self.value()
            .map_or_else(TypeItem::unbounded_boxed, |__value_id| {
                alloc_current(clone_id(
                    with_item(__value_id, |value| value.return_type(__value_id))
                        .unwrap_or_else(TypeItem::unbounded_boxed),
                ))
            })
    }

    pub(crate) fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |value| value.get_not_coerced(__value_id)).unwrap_or(self_id)
            },
        )
    }

    pub(crate) fn get_not_coerced_no_dup(self_id: ItemId) -> ItemId {
        self_id
    }

    pub(crate) fn get_through_register(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |value| value.get_through_register(__value_id))
                    .unwrap_or(self_id)
            },
        )
    }

    pub(crate) fn get_through_duplicate(&self, self_id: ItemId) -> ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                with_item(__value_id, |value| value.get_through_duplicate(__value_id))
                    .unwrap_or(self_id)
            },
        )
    }

    pub(crate) fn simplify(_implicit_coerce: &str, self_id: ItemId) -> ItemId {
        // Java simplify() returns this.
        self_id
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
