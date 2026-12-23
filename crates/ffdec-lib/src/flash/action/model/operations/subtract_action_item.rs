// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.SubtractActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`;
//! missing-result stance, see `arithmetic` module doc).

use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;

use ash_ast::as2::ast::{BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind, UnaryOperator};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::model::compoundable_binary_op_as12::CompoundableBinaryOpAs12;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_target_item::{NOPRECEDENCE, PRECEDENCE_ADDITIVE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::swf4::ActionSubtract;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::model::compoundable_binary_op::CompoundableBinaryOp;
use crate::graph::unit_arena::alloc_source_box_current;

/// Subtract (Java `SubtractActionItem`).
#[derive(Debug)]
pub struct SubtractActionItem {
    bin: BinaryOpItemBase,
}

impl SubtractActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
        }
    }
}

impl SubtractActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }
}

impl SubtractActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        left_side: ItemId,
        right_side: ItemId,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some("Number".to_string()),
                &BinaryOpItemBaseInputs {
                    dialect: Some(ActionGraphTargetDialect::instance()),
                    instruction,
                    line_start_item: line_start_ins,
                    precedence: PRECEDENCE_ADDITIVE,
                    left_side,
                    right_side,
                    operator: BinaryOperator::Sub,
                    coerce_left: Some("Number".to_string()),
                },
            ),
        }
    }

    /// Shared binary-operation state.
    #[must_use]
    pub fn binary_base(&self) -> &BinaryOpItemBase {
        &self.bin
    }

    /// Mutable shared binary-operation state.
    pub fn binary_base_mut(&mut self) -> &mut BinaryOpItemBase {
        &mut self.bin
    }
}

/// Zero-left check (Java `SubtractActionItem.appendTo`
/// first branch): a direct numeric zero, or a direct
/// string rendering as `"0"`.
pub(crate) fn left_is_zero(left: ItemId) -> bool {
    with_item(left, |left| {
        let Some(item) = left.as_item::<DirectValueActionItem>() else {
            return false;
        };
        match &item.value {
            PushValue::Float(value) => *value == 0.0,
            PushValue::Double(value) => *value == 0.0,
            PushValue::Int(value) => *value == 0,
            _ => item.is_string() && item.java_to_string() == "0",
        }
    })
    .unwrap_or_default()
}

impl SubtractActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        self.bin.base()
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        self.bin.base_mut()
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.bin.visit_children(visitor);
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        self.binary_base().needed_sources(self.base())
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        // Java SubtractActionItem.appendTo (coerce
        // arguments of nested toString dropped, as in
        // the BinaryOpItemBase port): a zero left side
        // prints as a bare unary minus over the right.
        if left_is_zero(self.bin.left_side) {
            let precedence = self.bin.base().precedence;
            let right_precedence =
                with_item(self.bin.right_side, GraphItem::get_precedence).unwrap_or_default();
            let right_expr = with_item(self.bin.right_side, |item| item.tokens(shared, state))
                .map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2);
            let right = if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
                As2Spanned::new(
                    As2Span::default(),
                    As2ExprKind::Parenthesis(Box::new(right_expr)),
                )
            } else {
                right_expr
            };
            return ItemTokens::as2_expr(As2Spanned::new(
                As2Span::default(),
                As2ExprKind::UnaryOperator(UnaryOperator::Sub, Box::new(right)),
            ));
        }
        self.bin.tokens_binary(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        self.bin.is_compile_time()
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.bin.is_variable_computed()
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let left = with_item(self.bin.left_side, GraphItem::get_result).unwrap_or_default()?;
        let right = with_item(self.bin.right_side, GraphItem::get_result).unwrap_or_default()?;
        Some(EcmaValue::Number(
            to_number_as2(&left) - to_number_as2(&right),
        ))
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.bin.has_side_effect()
    }

    pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
        self.bin.get_first_part()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<SubtractActionItem>()
            .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<SubtractActionItem>()
            .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl BinaryOp for SubtractActionItem {
    fn get_left_side(&self) -> ItemId {
        <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
    }

    fn get_right_side(&self) -> ItemId {
        <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
    }

    fn set_left_side(&mut self, value: ItemId) {
        <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
    }

    fn set_right_side(&mut self, value: ItemId) {
        <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
    }

    fn get_all_sub_items(&self) -> Vec<ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
    }

    fn get_operator(&self) -> BinaryOperator {
        <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
    }

    fn get_operator_instruction(&self) -> Vec<SourceId> {
        vec![alloc_source_box_current(Box::new(ActionSubtract::new()))]
    }
}

impl CompoundableBinaryOp for SubtractActionItem {}

impl CompoundableBinaryOpAs12 for SubtractActionItem {}

impl SimpleValue for SubtractActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
