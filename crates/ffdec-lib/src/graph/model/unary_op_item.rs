// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnaryOpItem`
//! (abstract in Java; here the shared base struct
//! [`UnaryOpItemBase`] embedding the Java `value` in
//! `TargetBase.value`, exactly as Java's `super(..., value)` does).
//!
//! `getNeededSources` needs no override: the value
//! rides in the base slot, so the trait default
//! already extends it (Java `UnaryOpItem` adds
//! `value` after `super`). `simplify` lands with
//! the simplification slice (see `binary_op_item.rs`
//! note).

use std::rc::Rc;

use ash_ast::as2::ast::{Affix, Expr as As2Expr, ExprKind as As2ExprKind, UnaryOperator};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, UnOp};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_item::defaults;
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::graph_target_item::simplify_something;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Shared unary-operation state (Java `UnaryOpItem` fields).
#[derive(Debug)]
pub struct UnaryOpItemBase {
    base: TargetBase,
    /// Operator (Java `operator`).
    pub operator: UnOp,
    /// Coerce value to this type (Java `coerce`).
    pub coerce: Option<String>,
}

impl UnaryOpItemBase {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            operator: self.operator,
            coerce: self.coerce.clone(),
        }
    }
}

impl UnaryOpItemBase {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            operator: self.operator,
            coerce: self.coerce.clone(),
        }
    }
}

impl UnaryOpItemBase {
    /// Constructs the shared unary-operation state (Java
    /// `UnaryOpItem` constructor; `value` goes into the base).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        instruction: Option<SourceId>,
        line_start_item: Option<SourceId>,
        precedence: i32,
        value: Option<ItemId>,
        operator: UnOp,
        coerce: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, instruction, line_start_item, precedence, value),
            operator,
            coerce,
        }
    }

    /// Shared base state.
    #[must_use]
    pub fn base(&self) -> &TargetBase {
        &self.base
    }

    /// Mutable shared base state.
    pub fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    /// The value item, if any (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<ItemId> {
        self.base.value
    }

    /// Java `appendTo`: operator, then the value parenthesized
    /// when its precedence exceeds this item's; `null` when no
    /// value. Unary-operation tokens as a structured fragment.
    #[must_use]
    pub fn tokens_unary(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if shared.is_as3() {
            ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Unary {
                op: self.operator,
                operand: Box::new(self.operand_as3(shared, state)),
            }))
        } else {
            let operand = self.operand_as2(shared, state);
            let kind = match as2_unary_operator(self.operator) {
                Some(op) => As2ExprKind::UnaryOperator(op, Box::new(operand)),
                None => As2ExprKind::TypeOf(Box::new(operand)),
            };
            ItemTokens::as2_expr(As2Spanned::new(As2Span::default(), kind))
        }
    }

    /// Operand as an AS3 expression (`null` literal when
    /// the value is missing; parenthesized on higher
    /// value precedence, per Java `appendTo`).
    fn operand_as3(&self, shared: &SharedContext, state: &RenderState) -> As3Expr {
        match self.base.value.and_then(item_rc) {
            Some(value) => {
                let expr = value.tokens(shared, state).expr_as3();
                if value.get_precedence() > self.base.precedence {
                    As3Expr::spanless(As3ExprKind::Paren(vec![expr]))
                } else {
                    expr
                }
            }
            None => As3Expr::spanless(As3ExprKind::Null),
        }
    }

    /// Operand as an AS2 expression (placeholder `null`
    /// when the value is missing; parenthesized on
    /// higher value precedence, per Java `appendTo`).
    fn operand_as2(&self, shared: &SharedContext, state: &RenderState) -> As2Expr {
        match self.base.value.and_then(item_rc) {
            Some(value) => {
                let expr = value.tokens(shared, state).expr_as2();
                if value.get_precedence() > self.base.precedence {
                    As2Spanned::new(As2Span::default(), As2ExprKind::Parenthesis(Box::new(expr)))
                } else {
                    expr
                }
            }
            None => As2Expr::placeholder("null".to_string()),
        }
    }

    /// Java `equals` for the base shape (value equality under
    /// `item_equals`; Java compares the raw `value` fields).
    #[must_use]
    pub fn base_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (
            self.base.value.and_then(item_rc),
            other.base.value.and_then(item_rc),
        ) {
            (Some(a), Some(b)) => a.item_equals(&b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Java `valueEquals` for the base shape.
    #[must_use]
    pub fn base_value_equals(&self, other: &UnaryOpItemBase) -> bool {
        match (
            self.base.value.and_then(item_rc),
            other.base.value.and_then(item_rc),
        ) {
            (Some(a), Some(b)) => objects_value_equals_rc(&a, &b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Java `hashCode()` = 3.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        3
    }
}

impl SimpleValue for UnaryOpItemBase {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl UnaryOpItemBase {
    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        defaults::visit_children(self.base(), visitor);
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.tokens_unary(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        // Java: value.isConvertedCompileTime(dependencies) after
        // adding value; structural recursion here (see binary_op_item).
        self.base.value.is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::is_converted_compile_time,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.base.value.is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::is_variable_computed,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.base.value.is_some_and(|__value_id| {
            with_item(
                __value_id,
                super::super::item_enum::GraphItem::has_side_effect,
            )
            .unwrap_or(false)
        })
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn simplify(&self, implicit_coerce: &str, _self_id: ItemId) -> ItemId {
        // Java UnaryOpItem.simplify (see BinaryOpItemBase note).
        let mut cloned = self.arena_copy();
        if let Some(value_id) = self.base.value
            && let Some(rc) = item_rc(value_id)
        {
            cloned.base.value = Some(rc.simplify(self.coerce.as_deref().unwrap_or(""), value_id));
        }
        let cloned_id = alloc_current(Box::new(cloned));
        simplify_something(cloned_id, implicit_coerce)
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<UnaryOpItemBase>() {
            Some(other_base) => self.base_equals(other_base),
            None => false,
        }
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        match other.as_item::<UnaryOpItemBase>() {
            Some(other_base) => self.base_value_equals(other_base),
            None => false,
        }
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl UnaryOp for UnaryOpItemBase {
    fn get_value(&self) -> Option<ItemId> {
        self.base.value
    }

    fn get_precedence(&self) -> i32 {
        self.base.precedence
    }
}

/// AS2 unary operator for a typed AS3 operator (`None`
/// for `typeof`, which has its own AS2 node kind).
fn as2_unary_operator(operator: UnOp) -> Option<UnaryOperator> {
    Some(match operator {
        UnOp::Neg => UnaryOperator::Sub,
        UnOp::Plus => UnaryOperator::Add,
        UnOp::Not => UnaryOperator::LogicalNot,
        UnOp::BitNot => UnaryOperator::BitNot,
        UnOp::PreInc => UnaryOperator::Increment(Affix::Prefix),
        UnOp::PostInc => UnaryOperator::Increment(Affix::Postfix),
        UnOp::PreDec => UnaryOperator::Decrement(Affix::Prefix),
        UnOp::PostDec => UnaryOperator::Decrement(Affix::Postfix),
        UnOp::Typeof => return None,
    })
}
