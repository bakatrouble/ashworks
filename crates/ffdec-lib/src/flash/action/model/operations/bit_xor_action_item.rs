// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.BitXorActionItem`
//! (split of the `operations` package module for the
//! <400-line layout limit; mapping in the port map;
//! `toSource` and missing-result stance as in
//! `arithmetic`).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::model::compoundable_binary_op_as12::CompoundableBinaryOpAs12;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_BITWISEXOR, PRECEDENCE_UNARY, TargetBase,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::direct_value_action_item::DirectValueActionItem;
use super::bitwise_binary_op_action_item::{BitwiseBinaryOpActionItemBase, binary_bitwise_tokens};

/// Bitwise XOR (Java `BitXorActionItem`): a right operand
/// of exactly 2^32-1 prints as bitwise NOT.
#[derive(Debug)]
pub struct BitXorActionItem {
    base: BitwiseBinaryOpActionItemBase,
}

impl BitXorActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl BitXorActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
        }
    }
}

impl BitXorActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            base: BitwiseBinaryOpActionItemBase::new(
                instruction,
                line_start_ins,
                PRECEDENCE_BITWISEXOR,
                left_side,
                right_side,
                "^",
                Some("int".to_string()),
                Some("int".to_string()),
            ),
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

impl GraphTargetItem for BitXorActionItem {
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
        self.base.bin.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.base.bin.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <BinaryOpItemBase as GraphTargetItem>::visit_children(self.binary_base(), visitor);
    }

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.base.bin.needed_sources(self)
    }

    #[expect(
        clippy::float_cmp,
        reason = "Java Double.equals(4.294967295E9) exact-value check for the NOT pattern"
    )]
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let right_is_mask =
            crate::graph::item_arena::with_item(self.binary_base().right_side, |item| {
                item.as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(|item| {
                    matches!(&item.value, PushValue::Double(value) if *value == 4_294_967_295.0)
                })
            })
            .unwrap_or(false);
        if right_is_mask {
            let left_side_precedence =
                crate::graph::item_arena::with_item(self.binary_base().left_side, |item| {
                    item.get_precedence()
                })
                .unwrap_or_default();
            let left_toks =
                crate::graph::item_arena::with_item(self.binary_base().left_side, |item| {
                    item.tokens_try_with(self.binary_base().left_side, local_data, "", false)
                        .render_as2()
                })
                .unwrap_or_default();
            let left_toks: String = if left_side_precedence > PRECEDENCE_UNARY {
                format!("({left_toks})")
            } else {
                left_toks
            };
            return ItemTokens::literal_as2(&format!("~{left_toks}"));
        }
        binary_bitwise_tokens(self.binary_base(), local_data)
    }

    fn is_compile_time(&self) -> bool {
        self.binary_base().is_compile_time()
    }

    fn is_variable_computed(&self) -> bool {
        self.binary_base().is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let left = crate::graph::item_arena::with_item(self.binary_base().left_side, |item| {
            item.get_result()
        })
        .unwrap_or_default()?;
        let right = crate::graph::item_arena::with_item(self.binary_base().right_side, |item| {
            item.get_result()
        })
        .unwrap_or_default()?;
        Some(EcmaValue::Number(f64::from(
            left.to_int32() ^ right.to_int32(),
        )))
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
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<BitXorActionItem>()
            .is_some_and(|other_item| self.binary_base().base_equals(other_item.binary_base()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<BitXorActionItem>()
            .is_some_and(|other_item| {
                self.binary_base()
                    .base_value_equals(other_item.binary_base())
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

impl BinaryOp for BitXorActionItem {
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

    fn get_operator(&self) -> &str {
        <BinaryOpItemBase as BinaryOp>::get_operator(self.binary_base())
    }

    fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
        vec![crate::graph::unit_arena::alloc_source_box_current(
            Box::new(crate::flash::action::swf5::ActionBitXor::new()),
        )]
    }
}

impl crate::graph::model::compoundable_binary_op::CompoundableBinaryOp for BitXorActionItem {}

impl CompoundableBinaryOpAs12 for BitXorActionItem {}

impl SimpleValue for BitXorActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
