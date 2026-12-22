// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.AddActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: Java's empty-string coerces
//! port as `None` (the simplify pass treats both as
//! no-coerce, as in the AVM2 items); `getResult`
//! requires both operand results (missing-result
//! stance, see `arithmetic` module doc).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::model::compoundable_binary_op_as12::CompoundableBinaryOpAs12;
use crate::flash::ecma::{to_float_point, to_number_as2};
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_ADDITIVE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Add (Java `AddActionItem`).
#[derive(Debug)]
pub struct AddActionItem {
    bin: BinaryOpItemBase,
    /// SWF5+ semantics flag (Java `version2`).
    pub version2: bool,
}

impl AddActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
            version2: self.version2,
        }
    }
}

impl AddActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
            version2: self.version2,
        }
    }
}

impl AddActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
        version2: bool,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(ActionGraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                PRECEDENCE_ADDITIVE,
                left_side,
                right_side,
                "+",
                None,
                None,
            ),
            version2,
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

    /// Java static result (port argument order
    /// `(left, right, version2)`; Java takes
    /// `(rightResult, leftResult, version2)`).
    #[must_use]
    pub fn java_get_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> EcmaValue {
        if version2 {
            if matches!(left, EcmaValue::Str(_)) || matches!(right, EcmaValue::Str(_)) {
                return EcmaValue::Str(format!(
                    "{}{}",
                    left.to_string_value(),
                    right.to_string_value()
                ));
            }
            return EcmaValue::Number(to_number_as2(left) + to_number_as2(right));
        }
        EcmaValue::Number(to_float_point(left) + to_float_point(right))
    }
}

impl GraphTargetItem for AddActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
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
        // Java AddActionItem.appendTo: when the right
        // precedence reaches this precedence, parenthesize
        // both sides asymmetrically (string + vs number +).
        let precedence = self.bin.base().precedence;
        let body: String = if crate::graph::item_arena::with_item(self.bin.right_side, |item| {
            item.get_precedence()
        })
        .unwrap_or_default()
            >= precedence
        {
            let left_toks = crate::graph::item_arena::with_item(self.bin.left_side, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default();
            let left_toks: String =
                if crate::graph::item_arena::with_item(self.bin.left_side, |item| {
                    item.get_precedence()
                })
                .unwrap_or_default()
                    > precedence
                {
                    format!("({left_toks})")
                } else {
                    left_toks
                };
            let operator = &self.bin.operator;
            format!(
                "{left_toks} {operator} ({})",
                crate::graph::item_arena::with_item(self.bin.right_side, |item| item
                    .tokens(local_data)
                    .render_as2())
                .unwrap_or_default()
            )
        } else {
            // into_as2 extracts the dialect tokens: the body
            // is assembled as dialect Tokens in this branch.
            self.bin.tokens_binary(local_data).render_as2()
        };
        ItemTokens::literal_as2(&(body))
    }

    fn is_compile_time(&self) -> bool {
        self.bin.is_compile_time()
    }

    fn is_variable_computed(&self) -> bool {
        self.bin.is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let left =
            crate::graph::item_arena::with_item(self.bin.left_side, |item| item.get_result())
                .unwrap_or_default()?;
        let right =
            crate::graph::item_arena::with_item(self.bin.right_side, |item| item.get_result())
                .unwrap_or_default()?;
        Some(Self::java_get_result(&left, &right, self.version2))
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

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AddActionItem>()
            .is_some_and(|other_item| {
                self.bin.base_equals(&other_item.bin) && self.version2 == other_item.version2
            })
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AddActionItem>()
            .is_some_and(|other_item| {
                self.bin.base_value_equals(&other_item.bin) && self.version2 == other_item.version2
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl BinaryOp for AddActionItem {
    fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
        <BinaryOpItemBase as BinaryOp>::get_left_side(&self.bin)
    }

    fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
        <BinaryOpItemBase as BinaryOp>::get_right_side(&self.bin)
    }

    fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
        <BinaryOpItemBase as BinaryOp>::set_left_side(&mut self.bin, value);
    }

    fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
        <BinaryOpItemBase as BinaryOp>::set_right_side(&mut self.bin, value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
    }

    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
    }

    fn get_operator(&self) -> &str {
        <BinaryOpItemBase as BinaryOp>::get_operator(&self.bin)
    }

    fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
        vec![crate::graph::unit_arena::alloc_source_box_current(
            Box::new(crate::flash::action::swf5::ActionAdd2::new()),
        )]
    }
}

impl crate::graph::model::compoundable_binary_op::CompoundableBinaryOp for AddActionItem {}

impl CompoundableBinaryOpAs12 for AddActionItem {}

impl SimpleValue for AddActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
