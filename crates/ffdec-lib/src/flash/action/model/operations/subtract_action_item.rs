// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.SubtractActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`;
//! missing-result stance, see `arithmetic` module doc).

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::model::compoundable_binary_op_as12::CompoundableBinaryOpAs12;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::ecma::to_number_as2;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, PRECEDENCE_ADDITIVE, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::direct_value_action_item::DirectValueActionItem;

/// Subtract (Java `SubtractActionItem`).
#[derive(Debug, Clone)]
pub struct SubtractActionItem {
    bin: BinaryOpItemBase,
}

impl SubtractActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        left_side: Box<dyn GraphTargetItem>,
        right_side: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(ActionGraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                PRECEDENCE_ADDITIVE,
                left_side,
                right_side,
                "-",
                Some("Number".to_string()),
                Some("Number".to_string()),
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
pub(crate) fn left_is_zero(left: &dyn GraphTargetItem) -> bool {
    let Some(item) = left.as_any().downcast_ref::<DirectValueActionItem>() else {
        return false;
    };
    match &item.value {
        PushValue::Float(value) => *value == 0.0,
        PushValue::Double(value) => *value == 0.0,
        PushValue::Int(value) => *value == 0,
        _ => item.is_string() && item.java_to_string() == "0",
    }
}

impl GraphTargetItem for SubtractActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        self.bin.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.bin.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <BinaryOpItemBase as GraphTargetItem>::visit_children(&self.bin, visitor);
    }

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.binary_base().needed_sources(self)
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java SubtractActionItem.appendTo (coerce
        // arguments of nested toString dropped, as in
        // the BinaryOpItemBase port).
        let precedence = self.bin.base().precedence;
        let body: genco_lang_as2::Tokens = if left_is_zero(self.bin.left_side.as_ref()) {
            let operator = &self.bin.operator;
            let right_toks = self.bin.right_side.tokens(local_data).into_as2();
            let right_precedence = self.bin.right_side.get_precedence();
            let right_toks: genco_lang_as2::Tokens =
                if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
                    quote!(($right_toks))
                } else {
                    right_toks
                };
            quote!($operator $right_toks)
        } else if self.bin.right_side.get_precedence() >= precedence {
            let left_toks = self.bin.left_side.tokens(local_data).into_as2();
            let left_toks: genco_lang_as2::Tokens =
                if self.bin.left_side.get_precedence() > precedence {
                    quote!(($left_toks))
                } else {
                    left_toks
                };
            let right_toks = self.bin.right_side.tokens(local_data).into_as2();
            let operator = &self.bin.operator;
            quote!($left_toks $operator ($right_toks))
        } else {
            // into_as2 extracts the dialect tokens: the body
            // is assembled as dialect Tokens in this branch.
            self.bin.tokens_binary(local_data).into_as2()
        };
        ItemTokens::As2(body)
    }

    fn is_compile_time(&self) -> bool {
        self.bin.is_compile_time()
    }

    fn is_variable_computed(&self) -> bool {
        self.bin.is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let left = self.bin.left_side.get_result()?;
        let right = self.bin.right_side.get_result()?;
        Some(EcmaValue::Number(
            to_number_as2(&left) - to_number_as2(&right),
        ))
    }

    fn has_side_effect(&self) -> bool {
        self.bin.has_side_effect()
    }

    fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
        self.bin.get_first_part()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<SubtractActionItem>()
            .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<SubtractActionItem>()
            .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
    }
}

impl BinaryOp for SubtractActionItem {
    fn get_left_side(&self) -> &dyn GraphTargetItem {
        <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
    }

    fn get_right_side(&self) -> &dyn GraphTargetItem {
        <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
    }

    fn set_left_side(&mut self, value: Box<dyn GraphTargetItem>) {
        <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
    }

    fn set_right_side(&mut self, value: Box<dyn GraphTargetItem>) {
        <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
    }

    fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
    }

    fn get_operator(&self) -> &str {
        <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
    }

    fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>> {
        vec![Rc::new(crate::flash::action::swf4::ActionSubtract::new()) as Rc<dyn GraphSourceItem>]
    }
}

impl crate::graph::model::compoundable_binary_op::CompoundableBinaryOp for SubtractActionItem {}

impl CompoundableBinaryOpAs12 for SubtractActionItem {}

impl SimpleValue for SubtractActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
