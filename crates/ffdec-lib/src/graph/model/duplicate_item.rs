// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.DuplicateItem`: duplicate item (stack dup).

use std::rc::Rc;

use ash_ast::as2::ast::Expr as As2Expr;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// DuplicateItem (Java `DuplicateItem`).
#[derive(Debug)]
pub struct DuplicateItem {
    base: TargetBase,
    /// Temporary index (Java `tempIndex`).
    pub temp_index: i32,
}

impl DuplicateItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
        }
    }
}

impl DuplicateItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
        }
    }
}

impl DuplicateItem {
    /// Constructs the item (Java constructor; value stored in the
    /// base `value` field as in Java `super(..., value)`).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
        temp_index: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
            temp_index,
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<ItemId> {
        self.base.value
    }
}

impl HasTempIndex for DuplicateItem {
    fn get_temp_index(&self) -> i32 {
        self.temp_index
    }
}

impl SimpleValue for DuplicateItem {
    fn is_simple_value(&self) -> bool {
        // Java: value is SimpleValue && value.isSimpleValue()
        self.value().is_some_and(|__value_id| {
            with_item(__value_id, SimpleValue::is_simple_value).unwrap_or(false)
        })
    }
}

impl DuplicateItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    // Java visit() is empty for DuplicateItem.
    pub(crate) fn visit_children(_visitor: &mut dyn GraphTargetVisitorInterface) {}

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let as3 = shared_is_as3(self.base().dialect.as_deref(), shared, state);
        if self.temp_index == 0 {
            // Java: `§§dup(<value>)` pseudo-call.
            if as3 {
                let args = self.value().map_or_else(Vec::new, |value_id| {
                    with_item(value_id, |value| {
                        vec![
                            value
                                .tokens_try_with(value_id, shared, state, "", false)
                                .expr_as3(),
                        ]
                    })
                    .unwrap_or_default()
                });
                ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
                    name: "§§dup".to_string(),
                    args,
                }))
            } else {
                let args = self.value().map_or_else(Vec::new, |value_id| {
                    with_item(value_id, |value| {
                        vec![
                            value
                                .tokens_try_with(value_id, shared, state, "", false)
                                .expr_as2(),
                        ]
                    })
                    .unwrap_or_default()
                });
                ItemTokens::as2_expr(As2Expr::pseudo_call("§§dup", args))
            }
        } else {
            let name = format!("_temp_{}", self.temp_index);
            if as3 {
                ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name))))
            } else {
                ItemTokens::as2_expr(As2Expr::ident(name))
            }
        }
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
