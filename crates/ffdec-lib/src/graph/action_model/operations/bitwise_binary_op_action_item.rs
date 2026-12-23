// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (base) of
//! `com.jpexs.decompiler.flash.action.model.operations.BitwiseBinaryOpActionItem`:
//! abstract intermediate (constructor + `operandToString`
//! override in Java); concrete bitwise items embed this
//! base, which embeds the shared `BinaryOpItemBase` with
//! the action dialect.
//!
//! Documented deviation: Java's virtual `operandToString`
//! dispatch has no port hook in `BinaryOpItemBase`, so
//! [`binary_bitwise_tokens`] replicates the
//! `BinaryOpItem.appendTo` parenthesis rules with the
//! bitwise operand printing (hex for large direct
//! numeric literals). The coerce argument of Java's
//! operand `toString` is dropped, as in the base port.

use ash_ast::as2::ast::{BinaryOperator, ExprKind as As2ExprKind};

use crate::graph::graph_target_item::GraphTargetItem;
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::action_model::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::graph::action_model::push_value::PushValue;
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::binary_op_item::BinaryOpItemBaseInputs;
use crate::graph::model::local_data::{RenderState, SharedContext};

use super::super::direct_value_action_item::DirectValueActionItem;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;

/// Shared bitwise-binary-operation state (Java
/// `BitwiseBinaryOpActionItem` fields via `BinaryOpItem`).
#[derive(Debug)]
pub struct BitwiseBinaryOpActionItemBase {
    /// Shared binary-operation state.
    pub bin: BinaryOpItemBase,
}

/// Arguments for [`new`].
pub struct BitwiseBinaryOpActionItemBaseInputs {
    pub instruction: Option<SourceId>,
    pub line_start_ins: Option<SourceId>,
    pub precedence: i32,
    pub left_side: ItemId,
    pub right_side: ItemId,
    pub operator: BinaryOperator,
    pub coerce_left: Option<String>,
    pub coerce_right: Option<String>,
}

impl BitwiseBinaryOpActionItemBase {
    /// Field-wise copy (explicit arena copy primitive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.arena_copy(),
        }
    }

    /// Field-wise mapped copy (sub-item ids remapped via
    /// `ItemArena::copy_subtree`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
        }
    }

    /// Constructs the shared state (Java constructor).
    #[must_use]
    pub fn new(args: BitwiseBinaryOpActionItemBaseInputs) -> Self {
        let BitwiseBinaryOpActionItemBaseInputs {
            instruction,
            line_start_ins,
            precedence,
            left_side,
            right_side,
            operator,
            coerce_left,
            coerce_right,
        } = args;
        Self {
            bin: BinaryOpItemBase::new(
                coerce_right,
                &BinaryOpItemBaseInputs {
                    dialect: Some(ActionGraphTargetDialect::instance()),
                    instruction,
                    line_start_item: line_start_ins,
                    precedence,
                    left_side,
                    right_side,
                    operator,
                    coerce_left,
                },
            ),
        }
    }
}

/// Bitwise operand printing (Java `operandToString`):
/// direct numeric literals above 9 print as even-length
/// uppercase hex (`0x…`), everything else delegates.
#[must_use]
pub fn operand_bitwise_tokens(
    operand: ItemId,
    shared: &SharedContext,
    state: &RenderState,
) -> ItemTokens {
    with_item(operand, |operand| {
        if let Some(item) = operand.as_item::<DirectValueActionItem>()
            && matches!(
                item.value,
                PushValue::Float(_) | PushValue::Double(_) | PushValue::Int(_)
            )
        {
            let value = item.get_as_long();
            if value > 9 {
                let mut hex = format!("{value:X}");
                if hex.len() % 2 == 1 {
                    hex.insert(0, '0');
                }
                return ItemTokens::as2_expr(ItemTokens::as2_parsed(&format!("0x{hex}")));
            }
        }
        operand.tokens(shared, state)
    })
    .unwrap_or_default()
}

/// `BinaryOpItem.appendTo` parenthesis rules with the
/// bitwise operand printing (see the module doc).
#[must_use]
pub fn binary_bitwise_tokens(
    bin: &BinaryOpItemBase,
    shared: &SharedContext,
    state: &RenderState,
) -> ItemTokens {
    let precedence = bin.get_precedence();
    let left_expr = operand_bitwise_tokens(bin.left_side, shared, state).expr_as2();
    let left_precedence = with_item(bin.left_side, GraphItem::get_precedence).unwrap_or_default();
    let left = if left_precedence > precedence && left_precedence != NOPRECEDENCE {
        As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Parenthesis(Box::new(left_expr)),
        )
    } else {
        left_expr
    };
    let right_precedence = with_item(bin.right_side, GraphItem::get_precedence).unwrap_or_default();
    let right_expr = operand_bitwise_tokens(bin.right_side, shared, state).expr_as2();
    let right = if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
        As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Parenthesis(Box::new(right_expr)),
        )
    } else {
        right_expr
    };
    ItemTokens::as2_expr(As2Spanned::new(
        As2Span::default(),
        As2ExprKind::BinaryOperator(bin.operator, Box::new(left), Box::new(right)),
    ))
}
