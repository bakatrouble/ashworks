// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.AddAVM2Item.java`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;

use ash_ast::as2::ast::BinaryOperator;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions::Add;
use crate::flash::abc::avm2::model::avm2_item::ins;
use crate::flash::ecma::ecma_script::to_number;
use crate::flash::ecma::ecma_script::to_primitive;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_ADDITIVE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::compoundable_binary_op::CompoundableBinaryOp;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::alloc_source_box_current;
use crate::graph::unit_arena::alloc_source_current;

/// AddAvm2Item (Java `AddAVM2Item`).
#[derive(Debug)]
pub struct AddAvm2Item {
    bin: BinaryOpItemBase,
}

impl AddAvm2Item {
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

impl AddAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }
}

impl AddAvm2Item {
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
                    precedence: PRECEDENCE_ADDITIVE,
                    left_side,
                    right_side,
                    operator: BinaryOperator::Add,
                    coerce_left: None,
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

impl AddAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        self.binary_base().base()
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        self.binary_base_mut().base_mut()
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        (self.binary_base()).visit_children(visitor);
    }

    pub(crate) fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        self.binary_base().needed_sources(self.base())
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        self.binary_base().tokens_binary(shared, state)
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        self.binary_base().is_compile_time()
    }

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.binary_base().is_variable_computed()
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        // Java AddAVM2Item.getResult (:78-87): both results
        // pass through EcmaScript.toPrimitive(x, "")
        // (objects become their toString form); string
        // concatenation when either side is a string,
        // else numeric addition.
        let left_raw =
            with_item(self.binary_base().left_side, GraphItem::get_result).unwrap_or_default()?;
        let right_raw =
            with_item(self.binary_base().right_side, GraphItem::get_result).unwrap_or_default()?;
        let left = to_primitive(&left_raw, "");
        let right = to_primitive(&right_raw, "");
        if matches!(left, EcmaValue::Str(_)) || matches!(right, EcmaValue::Str(_)) {
            return Some(EcmaValue::Str(format!(
                "{}{}",
                left.to_string_value(),
                right.to_string_value()
            )));
        }
        Some(EcmaValue::Number(to_number(&left) + to_number(&right)))
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.binary_base().has_side_effect()
    }

    pub(crate) fn get_first_part(&self) -> Option<GraphPartRef> {
        self.binary_base().get_first_part()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(&self, _self_id: ItemId) -> ItemId {
        let left_type = with_item(self.binary_base().left_side, |i| {
            i.return_type(self.binary_base().left_side)
        })
        .unwrap_or_else(TypeItem::unbounded_boxed);
        let right_type = with_item(self.binary_base().right_side, |i| {
            i.return_type(self.binary_base().right_side)
        })
        .unwrap_or_else(TypeItem::unbounded_boxed);
        let is_string = |item: ItemId| {
            with_item(item, |item| {
                item.as_item::<TypeItem>()
                    .is_some_and(|type_item| type_item.type_eq(&TypeItem::string()))
            })
            .unwrap_or_default()
        };
        if is_string(left_type) || is_string(right_type) {
            return alloc_current(Box::new(TypeItem::string()));
        }
        alloc_current(Box::new(TypeItem::number()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<AddAvm2Item>()
            .is_some_and(|other_item| self.binary_base().base_equals(other_item.binary_base()))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other.as_item::<AddAvm2Item>().is_some_and(|other_item| {
            self.binary_base()
                .base_value_equals(other_item.binary_base())
        })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl BinaryOp for AddAvm2Item {
    fn get_left_side(&self) -> ItemId {
        self.binary_base().get_left_side()
    }

    fn get_right_side(&self) -> ItemId {
        self.binary_base().get_right_side()
    }

    fn set_left_side(&mut self, value: ItemId) {
        self.binary_base_mut().set_left_side(value);
    }

    fn set_right_side(&mut self, value: ItemId) {
        self.binary_base_mut().set_right_side(value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(self.binary_base())
    }

    fn get_all_sub_items(&self) -> Vec<ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(self.binary_base())
    }

    fn get_operator(&self) -> BinaryOperator {
        self.binary_base().get_operator()
    }

    fn get_operator_instruction(&self) -> Vec<SourceId> {
        vec![alloc_source_box_current(Box::new(ins(Add, &[])))]
    }
}
impl CompoundableBinaryOp for AddAvm2Item {}

impl SimpleValue for AddAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
