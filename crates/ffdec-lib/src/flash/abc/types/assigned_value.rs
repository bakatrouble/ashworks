// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.types.AssignedValue`.

use crate::graph::graph_target_item::GraphTargetItem;
use crate::ir::{ExprRef, Stmt};

/// Assigned value for slots/consts (Java
/// `AssignedValue`).
pub struct AssignedValue {
    /// Command (Java `command`; nullable).
    pub command: Option<Box<dyn GraphTargetItem>>,
    /// Value (Java `value`).
    pub value: Box<dyn GraphTargetItem>,
    /// Initializer type (Java `initializer`).
    pub initializer: i32,
    /// Method index (Java `method`).
    pub method: i32,
}

impl AssignedValue {
    /// Constructs the assigned value (Java constructor).
    #[must_use]
    pub fn new(
        command: Option<Box<dyn GraphTargetItem>>,
        value: Box<dyn GraphTargetItem>,
        initializer: i32,
        method: i32,
    ) -> Self {
        Self {
            command,
            value,
            initializer,
            method,
        }
    }
}

/// IR assigned value for slots/consts (Plan D form of
/// `AssignedValue`: structured value/command instead of
/// legacy item boxes).
pub struct AssignedValueIr {
    /// Command statement (Java `command`; nullable).
    pub command: Option<Stmt>,
    /// Initializer value expression.
    pub value: ExprRef,
    /// Initializer type (Java `initializer`).
    pub initializer: i32,
    /// Method index (Java `method`).
    pub method: i32,
}

impl AssignedValueIr {
    /// Constructs the IR assigned value.
    #[must_use]
    pub fn new(command: Option<Stmt>, value: ExprRef, initializer: i32, method: i32) -> Self {
        Self {
            command,
            value,
            initializer,
            method,
        }
    }
}
