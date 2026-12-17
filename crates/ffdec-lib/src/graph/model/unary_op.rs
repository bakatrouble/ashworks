// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnaryOp` (interface).

use crate::graph::graph_target_item::GraphTargetItem;

/// Unary operator interface (Java `UnaryOp`).
pub trait UnaryOp {
    /// Value (Java `getValue()`; `None` for Java `null` value).
    fn get_value(&self) -> Option<&dyn GraphTargetItem>;
    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32;
}
