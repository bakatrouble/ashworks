// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the bitwise AS2 operations extending
//! `BitwiseBinaryOpActionItem`: `BitAndActionItem`,
//! `BitOrActionItem`, `BitXorActionItem` (split of the
//! `operations` package module; mapping in the port
//! map).
//!
//! Documented deviations: `toSource` deferred with
//! the `ActionSourceGenerator` slice; `getResult`
//! requires both operand results (missing-result
//! stance, see `arithmetic` module doc).

use std::any::Any;

use ash_ast::as2::ast::BinaryOperator;

use crate::flash::EcmaValue;
use crate::flash::action::model::compoundable_binary_op_as12::CompoundableBinaryOpAs12;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_BITWISEAND, PRECEDENCE_BITWISEOR, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::bitwise_binary_op_action_item::{
    BitwiseBinaryOpActionItemBase, BitwiseBinaryOpActionItemBaseArgs, binary_bitwise_tokens,
};
use crate::flash::action::swf5::ActionBitAnd;
use crate::flash::action::swf5::ActionBitOr;

pub(crate) fn bit_and_result(left: &EcmaValue, right: &EcmaValue) -> EcmaValue {
    EcmaValue::Number(f64::from(left.to_int32() & right.to_int32()))
}

pub(crate) fn bit_or_result(left: &EcmaValue, right: &EcmaValue) -> EcmaValue {
    EcmaValue::Number(f64::from(left.to_int32() | right.to_int32()))
}

macro_rules! bitwise_op_item {
    ($name:ident, $prec:expr, $op:expr, $result_fn:path, $op_action:path, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            base: BitwiseBinaryOpActionItemBase,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    base: self.base.arena_copy(),
                }
            }

            /// Field-wise mapped copy (sub-item ids remapped
            /// via `ItemArena::copy_subtree`).
            #[must_use]
            pub fn arena_copy_mapped(
                &self,
                arena: &mut crate::graph::item_arena::ItemArena,
            ) -> Self {
                Self {
                    base: self.base.arena_copy_mapped(arena),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                left_side: crate::graph::item_arena::ItemId,
                right_side: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    base: BitwiseBinaryOpActionItemBase::new(BitwiseBinaryOpActionItemBaseArgs {
                        instruction,
                        line_start_ins,
                        precedence: $prec,
                        left_side,
                        right_side,
                        operator: $op,
                        coerce_left: Some("int".to_string()),
                        coerce_right: Some("int".to_string()),
                    }),
                }
            }

            /// Shared binary-operation state.
            #[must_use]
            pub fn binary_base(&self) -> &BinaryOpItemBase {
                &self.base.bin
            }

            /// Mutable shared binary-operation state.
            pub fn binary_base_mut(&mut self) -> &mut BinaryOpItemBase {
                &mut self.base.bin
            }
        }

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable(
                &self,
                self_id: crate::graph::item_arena::ItemId,
            ) -> Option<crate::graph::item_arena::ItemId> {
                Some(self_id)
            }

            fn base(&self) -> &TargetBase {
                self.base.bin.base()
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                self.base.bin.base_mut()
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                <BinaryOpItemBase as GraphTargetItem>::visit_children(self.binary_base(), visitor);
            }

            fn get_needed_sources(
                &self,
            ) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
                self.base.bin.needed_sources(self)
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                binary_bitwise_tokens(self.binary_base(), local_data)
            }

            fn is_compile_time(&self) -> bool {
                self.binary_base().is_compile_time()
            }

            fn is_variable_computed(&self) -> bool {
                self.binary_base().is_variable_computed()
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let left =
                    crate::graph::item_arena::with_item(self.binary_base().left_side, |item| {
                        item.get_result()
                    })
                    .unwrap_or_default()?;
                let right =
                    crate::graph::item_arena::with_item(self.binary_base().right_side, |item| {
                        item.get_result()
                    })
                    .unwrap_or_default()?;
                Some($result_fn(&left, &right))
            }

            fn has_side_effect(&self) -> bool {
                self.binary_base().has_side_effect()
            }

            fn get_first_part(&self) -> Option<crate::graph::graph_part::GraphPartRef> {
                self.binary_base().get_first_part()
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                TypeItem::unbounded_boxed()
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

            fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| {
                        self.binary_base().base_equals(other_item.binary_base())
                    })
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                other
                    .as_any()
                    .downcast_ref::<$name>()
                    .is_some_and(|other_item| {
                        self.binary_base()
                            .base_value_equals(other_item.binary_base())
                    })
            }
        }

        impl BinaryOp for $name {
            fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
                <BinaryOpItemBase as BinaryOp>::get_left_side(self.binary_base())
            }

            fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
                <BinaryOpItemBase as BinaryOp>::get_right_side(self.binary_base())
            }

            fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
                <BinaryOpItemBase as BinaryOp>::set_left_side(self.binary_base_mut(), value);
            }

            fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
                <BinaryOpItemBase as BinaryOp>::set_right_side(self.binary_base_mut(), value);
            }

            fn get_precedence(&self) -> i32 {
                <BinaryOpItemBase as BinaryOp>::get_precedence(self.binary_base())
            }

            fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
                <BinaryOpItemBase as BinaryOp>::get_all_sub_items(self.binary_base())
            }

            fn get_operator(&self) -> BinaryOperator {
                <BinaryOpItemBase as BinaryOp>::get_operator(self.binary_base())
            }

            fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
                vec![crate::graph::unit_arena::alloc_source_box_current(
                    Box::new(<$op_action>::new()),
                )]
            }
        }

        impl crate::graph::model::compoundable_binary_op::CompoundableBinaryOp for $name {}

        impl CompoundableBinaryOpAs12 for $name {}

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

bitwise_op_item!(
    BitAndActionItem,
    PRECEDENCE_BITWISEAND,
    BinaryOperator::BitAnd,
    bit_and_result,
    ActionBitAnd,
    "Bitwise AND (Java `BitAndActionItem`)."
);
bitwise_op_item!(
    BitOrActionItem,
    PRECEDENCE_BITWISEOR,
    BinaryOperator::BitOr,
    bit_or_result,
    ActionBitOr,
    "Bitwise OR (Java `BitOrActionItem`)."
);
