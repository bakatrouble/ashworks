// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.StrictNeqAVM2Item.java`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! compile-time results use the primitive-domain ECMA
//! helpers in `flash::ecma`).
use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;

use ash_ast::as2::ast::BinaryOperator;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::ecma::ecma_equals;
use crate::graph::graph_target_item::{PRECEDENCE_EQUALITY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::not_equals_type_item::NotEqualsTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::if_condition::IfCondition;
use super::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictEq;
use crate::flash::abc::avm2::instructions::avm2_instructions::IfStrictNe;
use crate::flash::abc::avm2::instructions::avm2_instructions::Not;
use crate::flash::abc::avm2::instructions::avm2_instructions::StrictEquals;
use crate::flash::abc::avm2::model::avm2_item::ins;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::alloc_source_box_current;
use crate::graph::unit_arena::alloc_source_current;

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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        left_side: ItemId,
        right_side: ItemId,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                None,
                &BinaryOpItemBaseInputs {
                    dialect: Some(Avm2GraphTargetDialect::instance()),
                    instruction: instruction.map(|ins| alloc_source_current(ins)),
                    line_start_item: line_start_ins.map(|ins| alloc_source_current(ins)),
                    precedence: PRECEDENCE_EQUALITY,
                    left_side,
                    right_side,
                    operator: BinaryOperator::StrictNotEqual,
                    coerce_left: None,
                },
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

impl StrictNeqAvm2Item {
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
        let same_type = std::mem::discriminant(&left) == std::mem::discriminant(&right);
        Some(EcmaValue::Bool(!same_type || !ecma_equals(&left, &right)))
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.bin.has_side_effect()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::boolean()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<StrictNeqAvm2Item>()
            .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<StrictNeqAvm2Item>()
            .is_some_and(|other_item| self.bin.base_value_equals(&other_item.bin))
    }

    pub(crate) fn invert(&self, _src: Option<SourceId>, self_id: ItemId) -> ItemId {
        <Self as LogicalOpItem>::invert(self, None, self_id)
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl BinaryOp for StrictNeqAvm2Item {
    fn get_left_side(&self) -> ItemId {
        self.bin.get_left_side()
    }

    fn get_right_side(&self) -> ItemId {
        self.bin.get_right_side()
    }

    fn set_left_side(&mut self, value: ItemId) {
        self.bin.set_left_side(value);
    }

    fn set_right_side(&mut self, value: ItemId) {
        self.bin.set_right_side(value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(&self.bin)
    }

    fn get_all_sub_items(&self) -> Vec<ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(&self.bin)
    }

    fn get_operator(&self) -> BinaryOperator {
        self.bin.get_operator()
    }

    fn get_operator_instruction(&self) -> Vec<SourceId> {
        vec![
            alloc_source_box_current(Box::new(ins(StrictEquals, &[]))),
            alloc_source_box_current(Box::new(ins(Not, &[]))),
        ]
    }
}

impl IfCondition for StrictNeqAvm2Item {
    fn get_if_definition(&self) -> i32 {
        IfStrictNe
    }

    fn get_if_not_definition(&self) -> i32 {
        IfStrictEq
    }
}

impl LogicalOpItem for StrictNeqAvm2Item {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        let other_bin = BinaryOpItemBase::new(
            None,
            &BinaryOpItemBaseInputs {
                dialect: Some(Avm2GraphTargetDialect::instance()),
                instruction: self.bin.base().src,
                line_start_item: self.bin.base().line_start_item,
                precedence: PRECEDENCE_EQUALITY,
                left_side: self.bin.left_side,
                right_side: self.bin.right_side,
                operator: BinaryOperator::StrictEqual,
                coerce_left: None,
            },
        );
        alloc_current(Box::new(StrictEqAvm2Item::with_binary_base(other_bin)))
    }
}
impl NotEqualsTypeItem for StrictNeqAvm2Item {}

impl SimpleValue for StrictNeqAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
