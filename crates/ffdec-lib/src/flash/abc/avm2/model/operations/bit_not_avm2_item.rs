// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.BitNotAVM2Item.java`
//! Java overrides `operandToString` for large
//! integer operands (hex form); ported in `append_to`.

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// BitNotAvm2Item (Java `BitNotAVM2Item`).
#[derive(Debug)]
pub struct BitNotAvm2Item {
    unary: UnaryOpItemBase,
}

impl BitNotAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            unary: self.unary.arena_copy_mapped(arena),
        }
    }
}

impl BitNotAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            unary: self.unary.arena_copy(),
        }
    }
}

impl BitNotAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            unary: UnaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                line_start_ins.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
                PRECEDENCE_UNARY,
                Some(value),
                "~",
                Some("int".to_string()),
            ),
        }
    }

    /// Shared unary-operation state.
    #[must_use]
    pub fn unary_base(&self) -> &UnaryOpItemBase {
        &self.unary
    }

    /// Mutable shared unary-operation state.
    pub fn unary_base_mut(&mut self) -> &mut UnaryOpItemBase {
        &mut self.unary
    }
}

impl GraphTargetItem for BitNotAvm2Item {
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
        self.unary.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.unary.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        <UnaryOpItemBase as GraphTargetItem>::visit_children(&self.unary, visitor);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let value_toks: String = if let Some(value) = self
            .unary
            .get_value()
            .and_then(crate::graph::item_arena::item_rc)
        {
            let hex = value
                    .as_any()
                    .downcast_ref::<crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item>()
                    .and_then(|int_item| {
                        if int_item.value > 9 {
                            let mut hex = format!("{:X}", int_item.value);
                            if hex.len() % 2 == 1 {
                                hex = format!("0{hex}");
                            }
                            Some(hex)
                        } else {
                            None
                        }
                    });
            if let Some(hex) = hex {
                let text = format!("0x{hex}");
                ItemTokens::literal_as3(&text).render_as3()
            } else {
                value.tokens(local_data).render_as3()
            }
        } else {
            "null".to_string()
        };
        let operator = &self.unary.operator;
        ItemTokens::literal_as3(&format!("{operator}{value_toks}"))
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Java (long)(double)/(int)(double) casts mirror EcmaScript numeric conversion"
    )]
    fn get_result(&self) -> Option<EcmaValue> {
        let value = self
            .unary
            .get_value()
            .and_then(crate::graph::item_arena::item_rc)?;
        Some(EcmaValue::Number(
            !(value.get_result()?.to_number() as i64) as f64,
        ))
    }

    fn has_side_effect(&self) -> bool {
        self.unary.has_side_effect()
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::int()))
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
            .downcast_ref::<BitNotAvm2Item>()
            .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<BitNotAvm2Item>()
            .is_some_and(|other_item| self.unary.base_value_equals(&other_item.unary))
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

impl UnaryOp for BitNotAvm2Item {
    fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.unary.get_value()
    }

    fn get_precedence(&self) -> i32 {
        <UnaryOpItemBase as UnaryOp>::get_precedence(&self.unary)
    }
}

impl SimpleValue for BitNotAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
