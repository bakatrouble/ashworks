// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.operations.IfCondition`:
//! comparison binary ops expose their conditional-jump
//! opcode definitions for the graph restructuring passes.

use crate::graph::model::binary_op::BinaryOp;

/// If-condition interface (Java `IfCondition`, extends
/// `BinaryOp`).
pub trait IfCondition: BinaryOp {
    /// If-definition opcode (Java `getIfDefinition`).
    fn get_if_definition(&self) -> i32;
    /// If-not-definition opcode (Java
    /// `getIfNotDefinition`).
    fn get_if_not_definition(&self) -> i32;
}
