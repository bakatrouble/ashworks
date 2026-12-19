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
//! [`append_binary_bitwise`] replicates the
//! `BinaryOpItem.appendTo` parenthesis rules with the
//! bitwise operand printing (hex for large direct
//! numeric literals). The coerce argument of Java's
//! operand `toString` is dropped, as in the base port.

use std::rc::Rc;

use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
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
    /// Constructs the shared state (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        left_side: Box<dyn GraphTargetItem>,
        right_side: Box<dyn GraphTargetItem>,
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
pub fn operand_to_string_bitwise(
    operand: &dyn GraphTargetItem,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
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
            writer.append("0x");
            writer.append(&hex);
            return;
        }
    }
    operand.append_to(writer, local_data);
}

/// `BinaryOpItem.appendTo` parenthesis rules with the
/// bitwise operand printing (see the module doc).
pub fn append_binary_bitwise(
    bin: &BinaryOpItemBase,
    writer: &mut GraphTextWriter,
    local_data: &LocalData,
) {
    let precedence = bin.get_precedence();
    let left_precedence = bin.left_side.get_precedence();
    if left_precedence > precedence && left_precedence != NOPRECEDENCE {
        writer.append("(");
        operand_to_string_bitwise(bin.left_side.as_ref(), writer, local_data);
        writer.append(")");
    } else {
        operand_to_string_bitwise(bin.left_side.as_ref(), writer, local_data);
    }
    writer.append(" ");
    writer.append(&bin.operator);
    writer.append(" ");
    let right_precedence = bin.right_side.get_precedence();
    if right_precedence >= precedence && right_precedence != NOPRECEDENCE {
        writer.append("(");
        operand_to_string_bitwise(bin.right_side.as_ref(), writer, local_data);
        writer.append(")");
    } else {
        operand_to_string_bitwise(bin.right_side.as_ref(), writer, local_data);
    }
}
