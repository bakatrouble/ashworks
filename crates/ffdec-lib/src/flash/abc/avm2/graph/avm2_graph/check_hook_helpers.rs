// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper split of the `check` hook: strict-eq
//! side extraction and register-side analysis.
//! Step-7 flip onto IR expressions.

use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::ir::ops::BinOp;
use crate::ir::{ExprKind, ExprRef};

/// Left/right sides of a strict comparison.
pub(super) type StrictSides = (ExprRef, ExprRef);

pub(super) fn opt_part_eq(left: Option<&GraphPartRef>, right: Option<&GraphPartRef>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(a), Some(b)) => part_eq(a, b),
        _ => false,
    }
}

/// Strict-equality/inequality sides of an expression
/// (Java `StrictEqAvm2Item`/`StrictNeqAvm2Item`
/// binary sides).
pub(super) fn strict_sides(expr: &ExprRef) -> Option<StrictSides> {
    match &expr.kind {
        ExprKind::Binary {
            op: BinOp::StrictEq | BinOp::StrictNeq,
            left,
            right,
            ..
        } => Some((left.clone(), right.clone())),
        _ => None,
    }
}

pub(super) fn register_sides(left: &[ExprRef], right: &[ExprRef]) -> (i32, i32) {
    fn reg_of(expr: &ExprRef) -> Option<i32> {
        match &expr.kind {
            ExprKind::Local { reg, .. } => Some(*reg),
            _ => None,
        }
    }
    let mut left_reg: i32 = -1;
    let mut right_reg: i32 = -1;
    for i in 0..left.len() {
        if left_reg != -3
            && let Some(reg) = reg_of(&left[i])
        {
            if left_reg == -1 {
                left_reg = reg;
            } else if left_reg != reg {
                left_reg = -2;
            }
        } else {
            left_reg = -3;
        }
        if right_reg != -3
            && let Some(reg) = reg_of(&right[i])
        {
            if right_reg == -1 {
                right_reg = reg;
            } else if right_reg != reg {
                right_reg = -2;
            }
        } else {
            right_reg = -3;
        }
    }
    (left_reg, right_reg)
}
