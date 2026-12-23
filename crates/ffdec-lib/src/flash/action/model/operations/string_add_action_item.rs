// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.operations.StringAddActionItem`
//! (manual impl: its `UNBOUNDED` return type differs
//! from the comparison macro's `BOOLEAN`;
//! `toSource` and missing-result stance as in
//! `comparisons`).

use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;

use ash_ast::as2::ast::BinaryOperator;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::swf4::ActionStringAdd;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{PRECEDENCE_ADDITIVE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::alloc_source_box_current;

/// String add (Java `StringAddActionItem`).
#[derive(Debug)]
pub struct StringAddActionItem {
    bin: BinaryOpItemBase,
}

impl StringAddActionItem {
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

impl StringAddActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }
}

impl StringAddActionItem {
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
                Some("String".to_string()),
                &BinaryOpItemBaseInputs {
                    dialect: Some(ActionGraphTargetDialect::instance()),
                    instruction,
                    line_start_item: line_start_ins,
                    precedence: PRECEDENCE_ADDITIVE,
                    left_side,
                    right_side,
                    operator: BinaryOperator::StringAdd,
                    coerce_left: Some("String".to_string()),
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

impl StringAddActionItem {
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

    pub(crate) fn is_variable_computed(&self) -> bool {
        self.bin.is_variable_computed()
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let left = with_item(self.bin.left_side, GraphItem::get_result).unwrap_or_default()?;
        let right = with_item(self.bin.right_side, GraphItem::get_result).unwrap_or_default()?;
        Some(EcmaValue::Str(format!(
            "{}{}",
            left.to_string_value(),
            right.to_string_value()
        )))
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
            .as_item::<StringAddActionItem>()
            .is_some_and(|other_item| self.bin.base_equals(&other_item.bin))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<StringAddActionItem>()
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

impl BinaryOp for StringAddActionItem {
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
        vec![alloc_source_box_current(Box::new(ActionStringAdd::new()))]
    }
}

impl SimpleValue for StringAddActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
