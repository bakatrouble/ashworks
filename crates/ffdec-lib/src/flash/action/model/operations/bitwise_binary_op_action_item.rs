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

use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE};
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;

use super::super::direct_value_action_item::DirectValueActionItem;

/// Shared bitwise-binary-operation state (Java
/// `BitwiseBinaryOpActionItem` fields via `BinaryOpItem`).
#[derive(Debug, Clone)]
pub struct BitwiseBinaryOpActionItemBase {
    /// Shared binary-operation state.
    pub bin: BinaryOpItemBase,
}

impl BitwiseBinaryOpActionItemBase {
    /// Field-wise copy (explicit arena copy primitive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            bin: self.bin.clone(),
        }
    }

    /// Field-wise mapped copy (sub-item ids remapped via
    /// `ItemArena::copy_subtree`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            bin: self.bin.arena_copy_mapped(arena),
        }
    }

    /// Constructs the shared state (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        precedence: i32,
        left_side: crate::graph::item_arena::ItemId,
        right_side: crate::graph::item_arena::ItemId,
        operator: impl Into<String>,
        coerce_left: Option<String>,
        coerce_right: Option<String>,
    ) -> Self {
        Self {
            bin: BinaryOpItemBase::new(
                Some(ActionGraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                precedence,
                left_side,
                right_side,
                operator,
                coerce_left,
                coerce_right,
            ),
        }
    }
}

/// Bitwise operand printing (Java `operandToString`):
/// direct numeric literals above 9 print as even-length
/// uppercase hex (`0x…`), everything else delegates.
pub fn operand_bitwise_tokens(
    operand: &dyn GraphTargetItem,
    local_data: &LocalData,
) -> crate::graph::item_tokens::ItemTokens {
    if let Some(item) = operand.as_any().downcast_ref::<DirectValueActionItem>()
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
            return crate::graph::item_tokens::ItemTokens::literal_as2(&format!("0x{hex}"));
        }
    }
    operand.tokens(local_data)
}

/// `BinaryOpItem.appendTo` parenthesis rules with the
/// bitwise operand printing (see the module doc).
#[must_use]
pub fn binary_bitwise_tokens(
    bin: &BinaryOpItemBase,
    local_data: &LocalData,
) -> crate::graph::item_tokens::ItemTokens {
    let precedence = bin.get_precedence();
    let left_toks = crate::graph::item_arena::with_item(bin.left_side, |item| {
        operand_bitwise_tokens(item, local_data).render_as2()
    })
    .unwrap_or_default();
    let left_precedence =
        crate::graph::item_arena::with_item(bin.left_side, |item| item.get_precedence())
            .unwrap_or_default();
    let left_toks: String = if left_precedence > precedence && left_precedence != NOPRECEDENCE {
        format!("({left_toks})")
    } else {
        left_toks
    };
    let right_precedence =
        crate::graph::item_arena::with_item(bin.right_side, |item| item.get_precedence())
            .unwrap_or_default();
    let right_toks = crate::graph::item_arena::with_item(bin.right_side, |item| {
        operand_bitwise_tokens(item, local_data).render_as2()
    })
    .unwrap_or_default();
    let right_toks: String = if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
        format!("({right_toks})")
    } else {
        right_toks
    };
    let operator = &bin.operator;
    crate::graph::item_tokens::ItemTokens::literal_as2(&format!(
        "{left_toks} {operator} {right_toks}"
    ))
}
