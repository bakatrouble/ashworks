// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `TypeOfActionItem.java` and
//! `MBStringLengthActionItem.java` (grouped: both are
//! unary value items whose custom `appendTo`
//! precedence handling differs from the plain macro
//! items in `unary_action_items`; mapping recorded in
//! the port map).
//!
//! Documented deviations: `toSource` deferred;
//! `spaceBeforeCallParenthesis` landed (6e-110); `TypeOf.isCompileTime`'s
//! dependency-set cycle guard is dropped (port box
//! trees cannot cycle).

mod copy_impl;

use ash_ast::as2::ast::{Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::{ItemTokens, as2_typeof_expr};
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_target_item::helpers::objects_value_equals_rc;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::unit_arena::must_rc;

/// Type-of (Java `TypeOfActionItem`).
#[derive(Debug)]
pub struct TypeOfActionItem {
    action_item: ActionItemBase,
}

impl TypeOfActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_UNARY,
                Some(value),
            ),
        }
    }

    /// The operand (Java `value` field; always set by
    /// the constructor).
    #[must_use]
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }

    /// Java static result (`EcmaScript.type` name).
    #[must_use]
    pub fn java_get_result(value: &EcmaValue) -> EcmaValue {
        EcmaValue::Str(
            match value {
                EcmaValue::Str(_) => "string",
                EcmaValue::Bool(_) => "boolean",
                EcmaValue::Number(_) => "number",
                EcmaValue::Null => "null",
                EcmaValue::Undefined => "undefined",
                EcmaValue::Object(_)
                | EcmaValue::Array(_)
                | EcmaValue::NotCompileTime(_)
                | EcmaValue::Decimal(_) => "object",
                EcmaValue::Float4(_) => "float4",
            }
            .to_string(),
        )
    }
}

impl TypeOfActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let value_toks = self.value().tokens(shared, state).render_as2();
        ItemTokens::as2_expr(as2_typeof_expr(
            &value_toks,
            self.value().get_precedence() > PRECEDENCE_UNARY,
        ))
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        self.value().is_compile_time()
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let value = self.value().get_result()?;
        Some(Self::java_get_result(&value))
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<TypeOfActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<TypeOfActionItem>()
            .is_some_and(|other_item| objects_value_equals_rc(&self.value(), &other_item.value()))
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for TypeOfActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TypeOfActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// MB string length (Java `MBStringLengthActionItem`).
#[derive(Debug)]
pub struct MBStringLengthActionItem {
    action_item: ActionItemBase,
}

impl MBStringLengthActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
        }
    }

    /// The operand (Java `value` field; always set by
    /// the constructor).
    #[must_use]
    pub fn value(&self) -> ItemRc {
        must_rc(self.action_item.base.value_required())
    }
}

impl MBStringLengthActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let value_expr = self.value().tokens(shared, state).expr_as2();
        let arg = if self.value().get_precedence() > PRECEDENCE_PRIMARY {
            As2Spanned::new(
                As2Span::default(),
                As2ExprKind::Parenthesis(Box::new(value_expr)),
            )
        } else {
            value_expr
        };
        ItemTokens::as2_expr(As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Call {
                name: Box::new(As2Expr::ident("mblength")),
                args: vec![arg],
            },
        ))
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let value = self.value().get_result()?;
        let length = value.to_string_value().encode_utf16().count();
        Some(EcmaValue::Number(to_number_as2(&EcmaValue::Number(
            f64::from(i32::try_from(length).unwrap_or(i32::MAX)),
        ))))
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<MBStringLengthActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<MBStringLengthActionItem>()
            .is_some_and(|other_item| objects_value_equals_rc(&self.value(), &other_item.value()))
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for MBStringLengthActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for MBStringLengthActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
