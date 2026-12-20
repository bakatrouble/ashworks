// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement/expression shape helpers shared by the
//! initializer analysis scans (split of `mod.rs` for
//! the layout limit).

use crate::ir::{ExprKind, ExprRef};

/// Assignment parts of a statement: `(target, value,
/// init_property)` for assign statement/expression forms.
#[must_use]
pub(crate) fn stmt_assign_parts(
    stmt: &crate::ir::Stmt,
) -> Option<(ExprRef, Option<ExprRef>, bool)> {
    match stmt {
        crate::ir::Stmt::Assign { target, value, .. } => {
            Some((target.clone(), value.clone(), false))
        }
        crate::ir::Stmt::Expr(e) => {
            if let ExprKind::Assign {
                target,
                value,
                init_property,
                ..
            } = &e.kind
            {
                Some((target.clone(), value.clone(), *init_property))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Set-local parts of a statement: `(reg, value)` for
/// set-local statement/expression forms.
#[must_use]
pub(crate) fn stmt_set_local_parts(stmt: &crate::ir::Stmt) -> Option<(i32, Option<ExprRef>)> {
    match stmt {
        crate::ir::Stmt::AssignLocal { reg, value, .. } => Some((*reg, value.clone())),
        crate::ir::Stmt::Expr(e) => {
            if let ExprKind::AssignLocal { reg, value, .. } = &e.kind {
                Some((*reg, value.clone()))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Uncoerced view of an expression (Java
/// `get_not_coerced`).
#[must_use]
pub(crate) fn uncoerced(expr: &ExprRef) -> &ExprRef {
    match &expr.kind {
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => uncoerced(value),
        _ => expr,
    }
}
