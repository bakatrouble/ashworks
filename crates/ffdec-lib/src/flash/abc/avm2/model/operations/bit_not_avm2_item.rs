// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.BitNotAVM2Item.java`
//! Java overrides `operandToString` for large
//! integer operands (hex form); ported in `append_to`.

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, UnOp};
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::graph::graph_target_item::{PRECEDENCE_UNARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::item_rc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use crate::graph::unit_arena::alloc_source_current;
use crate::numconv::{count_f64_i64, sat_i64};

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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
        value: ItemId,
    ) -> Self {
        Self {
            unary: UnaryOpItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction.map(|ins| alloc_source_current(ins)),
                line_start_ins.map(|ins| alloc_source_current(ins)),
                PRECEDENCE_UNARY,
                Some(value),
                UnOp::BitNot,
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

impl BitNotAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        self.unary.base()
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        self.unary.base_mut()
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        self.unary.visit_children(visitor);
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let operand = if let Some(value) = self.unary.get_value().and_then(item_rc) {
            let hex = value
                .as_item::<IntegerValueAvm2Item>()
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
            match hex {
                Some(hex) => {
                    let text = format!("0x{hex}");
                    As3Expr::spanless(As3ExprKind::Number(text))
                }
                None => value.tokens(shared, state).expr_as3(),
            }
        } else {
            As3Expr::spanless(As3ExprKind::Null)
        };
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Unary {
            op: self.unary.operator,
            operand: Box::new(operand),
        }))
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let value = self.unary.get_value().and_then(item_rc)?;
        Some(EcmaValue::Number(count_f64_i64(
            !(sat_i64(value.get_result()?.to_number())),
        )))
    }

    pub(crate) fn has_side_effect(&self) -> bool {
        self.unary.has_side_effect()
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::int()))
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<BitNotAvm2Item>()
            .is_some_and(|other_item| self.unary.base_equals(&other_item.unary))
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<BitNotAvm2Item>()
            .is_some_and(|other_item| self.unary.base_value_equals(&other_item.unary))
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl UnaryOp for BitNotAvm2Item {
    fn get_value(&self) -> Option<ItemId> {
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
