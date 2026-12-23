// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BinaryOp` (interface):
//! an operation on two operands.

/// Binary operation interface (Java `BinaryOp`).
use ash_ast::as2::ast::BinaryOperator;

use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
pub trait BinaryOp {
    /// Left side (Java `getLeftSide()`).
    fn get_left_side(&self) -> ItemId;
    /// Right side (Java `getRightSide()`).
    fn get_right_side(&self) -> ItemId;
    /// Sets left side (Java `setLeftSide`).
    fn set_left_side(&mut self, value: ItemId);
    /// Sets right side (Java `setRightSide`).
    fn set_right_side(&mut self, value: ItemId);
    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32;
    /// All sub items (Java `getAllSubItems()`); arena ids of
    /// the live operand items.
    fn get_all_sub_items(&self) -> Vec<ItemId>;
    /// Operator (Java `getOperator()`).
    fn get_operator(&self) -> BinaryOperator;
    /// Operator instruction (Java `getOperatorInstruction()`).
    fn get_operator_instruction(&self) -> Vec<SourceId>;
}
