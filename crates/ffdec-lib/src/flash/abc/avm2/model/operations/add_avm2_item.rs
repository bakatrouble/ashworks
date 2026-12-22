// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.AddAVM2Item.java`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_ADDITIVE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::compoundable_binary_op::CompoundableBinaryOp;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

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
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                line_start_ins.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                PRECEDENCE_ADDITIVE,
                left_side,
                right_side,
                "+",
                None,
                None,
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

impl GraphTargetItem for AddAvm2Item {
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
        self.binary_base().base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.binary_base_mut().base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <BinaryOpItemBase as GraphTargetItem>::visit_children(self.binary_base(), visitor);
    }

    fn get_needed_sources(&self) -> Vec<crate::graph::graph_source_item_pos::GraphSourceItemPos> {
        self.binary_base().needed_sources(self)
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let bin = self.binary_base();
        let left_toks = crate::graph::item_arena::with_item(bin.left_side, |item| {
            item.tokens(local_data).render_as3()
        })
        .unwrap_or_default();
        let operator = &bin.operator;
        let body: String =
            if crate::graph::item_arena::with_item(bin.right_side, |item| item.get_precedence())
                .unwrap_or_default()
                >= bin.base().precedence
            {
                let left_toks: String =
                    if crate::graph::item_arena::with_item(bin.left_side, |item| {
                        item.get_precedence()
                    })
                    .unwrap_or_default()
                        > bin.base().precedence
                    {
                        format!("({left_toks})")
                    } else {
                        left_toks
                    };
                format!(
                    "{left_toks} {operator} ({})",
                    crate::graph::item_arena::with_item(bin.right_side, |item| item
                        .tokens(local_data)
                        .render_as3())
                    .unwrap_or_default()
                )
            } else {
                // into_as3 extracts the dialect tokens: the body
                // is assembled as dialect Tokens in this branch.
                bin.tokens_binary(local_data).render_as3()
            };
        ItemTokens::literal_as3(&(body))
    }

    fn is_compile_time(&self) -> bool {
        self.binary_base().is_compile_time()
    }

    fn is_variable_computed(&self) -> bool {
        self.binary_base().is_variable_computed()
    }

    fn get_result(&self) -> Option<EcmaValue> {
        // Java AddAVM2Item.getResult (:78-87): both results
        // pass through EcmaScript.toPrimitive(x, "")
        // (objects become their toString form); string
        // concatenation when either side is a string,
        // else numeric addition.
        let left_raw = crate::graph::item_arena::with_item(self.binary_base().left_side, |item| {
            item.get_result()
        })
        .unwrap_or_default()?;
        let right_raw =
            crate::graph::item_arena::with_item(self.binary_base().right_side, |item| {
                item.get_result()
            })
            .unwrap_or_default()?;
        let left = crate::flash::ecma::ecma_script::to_primitive(&left_raw, "");
        let right = crate::flash::ecma::ecma_script::to_primitive(&right_raw, "");
        if matches!(left, EcmaValue::Str(_)) || matches!(right, EcmaValue::Str(_)) {
            return Some(EcmaValue::Str(format!(
                "{}{}",
                left.to_string_value(),
                right.to_string_value()
            )));
        }
        Some(EcmaValue::Number(
            crate::flash::ecma::ecma_script::to_number(&left)
                + crate::flash::ecma::ecma_script::to_number(&right),
        ))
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
        let left_type = crate::graph::item_arena::with_item(self.binary_base().left_side, |i| {
            i.return_type(self.binary_base().left_side)
        })
        .unwrap_or_else(|| {
            crate::graph::item_arena::alloc_current(
                crate::graph::type_item::TypeItem::unbounded_boxed(),
            )
        });
        let right_type = crate::graph::item_arena::with_item(self.binary_base().right_side, |i| {
            i.return_type(self.binary_base().right_side)
        })
        .unwrap_or_else(|| {
            crate::graph::item_arena::alloc_current(
                crate::graph::type_item::TypeItem::unbounded_boxed(),
            )
        });
        let is_string = |item: &dyn GraphTargetItem| {
            item.as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|type_item| type_item.type_eq(&TypeItem::string()))
        };
        if is_string(&**crate::graph::unit_arena::must_rc(left_type))
            || is_string(&**crate::graph::unit_arena::must_rc(right_type))
        {
            return crate::graph::item_arena::alloc_current(Box::new(TypeItem::string()));
        }
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::number()))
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
            .downcast_ref::<AddAvm2Item>()
            .is_some_and(|other_item| self.binary_base().base_equals(other_item.binary_base()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AddAvm2Item>()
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

impl BinaryOp for AddAvm2Item {
    fn get_left_side(&self) -> crate::graph::item_arena::ItemId {
        self.binary_base().get_left_side()
    }

    fn get_right_side(&self) -> crate::graph::item_arena::ItemId {
        self.binary_base().get_right_side()
    }

    fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.binary_base_mut().set_left_side(value);
    }

    fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId) {
        self.binary_base_mut().set_right_side(value);
    }

    fn get_precedence(&self) -> i32 {
        <BinaryOpItemBase as BinaryOp>::get_precedence(self.binary_base())
    }

    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId> {
        <BinaryOpItemBase as BinaryOp>::get_all_sub_items(self.binary_base())
    }

    fn get_operator(&self) -> &str {
        self.binary_base().get_operator()
    }

    fn get_operator_instruction(&self) -> Vec<crate::graph::item_arena::SourceId> {
        vec![crate::graph::unit_arena::alloc_source_box_current(
            Box::new(crate::flash::abc::avm2::model::avm2_item::ins(
                crate::flash::abc::avm2::instructions::avm2_instructions::Add,
                &[],
            )),
        )]
    }
}
impl CompoundableBinaryOp for AddAvm2Item {}

impl SimpleValue for AddAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
