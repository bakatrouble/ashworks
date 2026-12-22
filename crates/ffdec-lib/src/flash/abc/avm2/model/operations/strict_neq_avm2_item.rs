// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.StrictNeqAVM2Item.java`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! compile-time results use the primitive-domain ECMA
//! helpers in `flash::ecma`).
use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::ecma::ecma_equals;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_EQUALITY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::not_equals_type_item::NotEqualsTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::if_condition::IfCondition;
use super::strict_eq_avm2_item::StrictEqAvm2Item;

/// StrictNeqAvm2Item (Java `StrictNeqAVM2Item`).
#[derive(Debug)]
pub struct StrictNeqAvm2Item {
    bin: BinaryOpItemBase,
}

impl StrictNeqAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
        }
    }
}

impl StrictNeqAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }
}

impl StrictNeqAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                line_start_ins.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                PRECEDENCE_EQUALITY,
                left_side,
                right_side,
                "!==",
                None,
                None,
            ),
        }
    }

    /// Constructs from shared binary state (used by the
    /// counterpart's `invert`).
    #[must_use]
    pub(crate) fn with_binary_base(bin: BinaryOpItemBase) -> Self {
        Self { bin }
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

impl GraphTargetItem for StrictNeqAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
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
        self.bin.tokens_binary(local_data)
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
        let same_type = std::mem::discriminant(&left) == std::mem::discriminant(&right);
        Some(EcmaValue::Bool(!same_type || !ecma_equals(&left, &right)))
    }

    fn has_side_effect(&self) -> bool {
        self.bin.has_side_effect()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::boolean()))
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<StrictNeqAvm2Item>()
            .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<StrictNeqAvm2Item>()
            .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
    }

    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        <Self as LogicalOpItem>::invert(self, None, self_id)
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

impl BinaryOp for StrictNeqAvm2Item {
    fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
        self.bin.get_left_side()
    }

    fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
        self.bin.get_right_side()
    }

    fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.bin.set_left_side(value);
    }

    fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.bin.set_right_side(value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
    }

    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
    }

    fn get_operator(&self) -> &str {
        self.bin.get_operator()
    }

    fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
        vec![
            crate::graph::unit_arena::alloc_source_box_current(Box::new(
                crate::flash::abc::avm2::model::avm2_item::ins(
                    crate::flash::abc::avm2::instructions::avm2_instructions::StrictEquals,
                    &[],
                ),
            )),
            crate::graph::unit_arena::alloc_source_box_current(Box::new(
                crate::flash::abc::avm2::model::avm2_item::ins(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Not,
                    &[],
                ),
            )),
        ]
    }
}

impl IfCondition for StrictNeqAvm2Item {
    fn get_if_definition(&self) -> i32 {
        crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictNe
    }

    fn get_if_not_definition(&self) -> i32 {
        crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq
    }
}

impl LogicalOpItem for StrictNeqAvm2Item {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        let other_bin = BinaryOpItemBase::new(
            Some(Avm2GraphTargetDialect::instance()),
            self.bin.base().src,
            self.bin.base().line_start_item,
            PRECEDENCE_EQUALITY,
            self.bin.left_side,
            self.bin.right_side,
            "===",
            None,
            None,
        );
        crate::graph::item_arena::alloc_current(Box::new(StrictEqAvm2Item::with_binary_base(
            other_bin,
        )))
    }
}
impl NotEqualsTypeItem for StrictNeqAvm2Item {}

impl SimpleValue for StrictNeqAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
