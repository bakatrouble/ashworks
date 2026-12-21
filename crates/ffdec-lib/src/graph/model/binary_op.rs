// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BinaryOp` (interface):
//! an operation on two operands.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;

/// Binary operation interface (Java `BinaryOp`).
pub trait BinaryOp {
    /// Left side (Java `getLeftSide()`).
    fn get_left_side(&self) -> crate::graph::item_arena::ItemRc;
    /// Right side (Java `getRightSide()`).
    fn get_right_side(&self) -> crate::graph::item_arena::ItemRc;
    /// Sets left side (Java `setLeftSide`).
    fn set_left_side(&mut self, value: crate::graph::item_arena::ItemId);
    /// Sets right side (Java `setRightSide`).
    fn set_right_side(&mut self, value: crate::graph::item_arena::ItemId);
    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32;
    /// All sub items (Java `getAllSubItems()`); arena ids of
    /// the live operand items.
    fn get_all_sub_items(&self) -> Vec<crate::graph::item_arena::ItemId>;
    /// Operator text (Java `getOperator()`).
    fn get_operator(&self) -> &str;
    /// Operator instruction (Java `getOperatorInstruction()`).
    fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>>;
}
