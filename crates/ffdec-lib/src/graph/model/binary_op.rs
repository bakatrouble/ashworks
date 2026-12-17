// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.BinaryOp` (interface):
//! an operation on two operands.

use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;

/// Binary operation interface (Java `BinaryOp`).
pub trait BinaryOp {
    /// Left side (Java `getLeftSide()`).
    fn get_left_side(&self) -> &dyn GraphTargetItem;
    /// Right side (Java `getRightSide()`).
    fn get_right_side(&self) -> &dyn GraphTargetItem;
    /// Sets left side (Java `setLeftSide`).
    fn set_left_side(&mut self, value: Box<dyn GraphTargetItem>);
    /// Sets right side (Java `setRightSide`).
    fn set_right_side(&mut self, value: Box<dyn GraphTargetItem>);
    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32;
    /// All sub items (Java `getAllSubItems()`); Java returns live
    /// references — Rust returns clones via `clone_box`.
    fn get_all_sub_items(&self) -> Vec<Box<dyn GraphTargetItem>>;
    /// Operator text (Java `getOperator()`).
    fn get_operator(&self) -> &str;
    /// Operator instruction (Java `getOperatorInstruction()`).
    fn get_operator_instruction(&self) -> Vec<Rc<dyn GraphSourceItem>>;
}
