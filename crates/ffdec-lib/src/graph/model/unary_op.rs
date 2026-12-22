// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.UnaryOp` (interface).

/// Unary operator interface (Java `UnaryOp`).
use crate::graph::item_arena::ItemId;
pub trait UnaryOp {
    /// Value (Java `getValue()`; `None` for Java `null` value).
    fn get_value(&self) -> Option<ItemId>;
    /// Precedence (Java `getPrecedence()`).
    fn get_precedence(&self) -> i32;
}
