// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.PopItem`: pop item
//! from the stack, with the Java static creation-order counter
//! (`AtomicLong NEXT_ORDER`) as a process-wide atomic.

use std::any::Any;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::flash::EcmaValue;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::clone_id;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

static NEXT_ORDER: AtomicI64 = AtomicI64::new(0);

/// Pop item (Java `PopItem`).
pub struct PopItem {
    base: TargetBase,
    /// Creation order (Java `order`).
    pub order: i64,
    /// The pushed value this pop reads, once resolved (Java
    /// `resolvedValue`).
    pub resolved_value: Option<ItemId>,
}

impl PopItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            order: self.order,
            resolved_value: self.resolved_value.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl PopItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            order: self.order,
            resolved_value: self.resolved_value,
        }
    }
}

impl std::fmt::Debug for PopItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PopItem")
            .field("order", &self.order)
            .field("has_resolved", &self.resolved_value.is_some())
            .finish_non_exhaustive()
    }
}

impl PopItem {
    /// Constructs a pop item (Java constructor; assigns the next
    /// creation order).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<SourceId>,
        line_start_ins: Option<SourceId>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            order: NEXT_ORDER.fetch_add(1, Ordering::SeqCst),
            resolved_value: None,
        }
    }

    /// A fresh pop item on the translate stack's fallback (Java
    /// `TranslateStack.getPop` creates `new PopItem(null,null,null)`;
    /// used by the stack slice).
    #[must_use]
    pub fn fresh_for_stack() -> Self {
        Self::new(None, None, None)
    }
}

impl SimpleValue for PopItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl GraphTargetItem for PopItem {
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

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(resolved) = self.resolved_value {
            visitor.visit(resolved);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let as3 = shared_is_as3(self.base().dialect.as_deref(), local_data);
        let resolved = self.resolved_value.and_then(item_rc);
        match (as3, resolved) {
            (true, Some(item)) => {
                let expr = item.tokens(local_data).expr_as3();
                let expr = if item.get_precedence() > PRECEDENCE_PRIMARY {
                    As3Expr::spanless(As3ExprKind::Paren(vec![expr]))
                } else {
                    expr
                };
                ItemTokens::as3_expr(expr)
            }
            (true, None) => ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
                name: "§§pop".to_string(),
                args: Vec::new(),
            })),
            (false, Some(item)) => {
                let expr = item.tokens(local_data).expr_as2();
                let expr = if item.get_precedence() > PRECEDENCE_PRIMARY {
                    As2Spanned::new(As2Span::default(), As2ExprKind::Parenthesis(Box::new(expr)))
                } else {
                    expr
                };
                ItemTokens::as2_expr(expr)
            }
            (false, None) => ItemTokens::as2_expr(As2Expr::pseudo_call("§§pop", Vec::new())),
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        self.resolved_value
            .map_or_else(TypeItem::unbounded_boxed, |resolved_id| {
                alloc_current(clone_id(
                    with_item(resolved_id, |resolved| resolved.return_type(resolved_id))
                        .unwrap_or(resolved_id),
                ))
            })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java: resolvedValue?.getResult() else Null.INSTANCE.
        Some(
            self.resolved_value
                .and_then(item_rc)
                .and_then(|resolved| resolved.get_result())
                .unwrap_or(EcmaValue::Null),
        )
    }

    fn has_side_effect(&self) -> bool {
        self.resolved_value
            .and_then(item_rc)
            .is_some_and(|resolved| resolved.has_side_effect())
            || self.resolved_value.is_none()
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}
