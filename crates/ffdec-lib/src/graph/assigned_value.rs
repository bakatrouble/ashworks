// SPDX-License-Identifier: LGPL-3.0-or-later
//! Assigned values for slots/consts (Java
//! `com.jpexs.decompiler.flash.abc.types.AssignedValue`;
//! IR form since the cutover).

use crate::graph::ir::{ExprRef, Stmt};

/// IR assigned value for slots/consts (direct form of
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
