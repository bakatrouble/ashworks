// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper split of the `check` hook: strict-eq
//! side extraction and register-side analysis.
//! Step-7 flip onto IR expressions.

use ffdec_graph::graph_part::{GraphPartRef, part_eq};
use ffdec_graph::ir::ops::BinOp;
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Stmt};
use ffdec_graph::loops::handle_loop::stmt_cond_expr;

/// Left/right sides of a strict comparison.
pub(super) type StrictSides = (ExprRef, ExprRef);

pub(super) fn opt_graph_part_eq(left: Option<&GraphPartRef>, right: Option<&GraphPartRef>) -> bool {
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
/// Register-side bundle of [`Avm2Graph::check_impl`].
pub(super) struct CheckRegisterSides {
    pub(super) case_values_map: Vec<ExprRef>,
    pub(super) left_reg: i32,
    pub(super) right_reg: i32,
}

/// Register-side/case-map phase of
/// [`Avm2Graph::check_impl`].
pub(super) fn check_impl_register_values(
    case_values_left: &[ExprRef],
    case_values_right: &[ExprRef],
    outs: &[Vec<Stmt>],
    switched_object: &mut Option<ExprRef>,
) -> CheckRegisterSides {
    // Determine whether local register is always on the
    // left or on the right side of === operator.
    let (left_reg, right_reg) = register_sides(case_values_left, case_values_right);
    let mut case_values_map: Vec<ExprRef> = case_values_left.to_vec();
    let local_expr = |reg: i32| {
        Expr::new(ExprKind::Local {
            reg,
            computed: None,
            ty: None,
            declared_ty: None,
        })
    };
    if left_reg >= 0 {
        *switched_object = Some(local_expr(left_reg));
        case_values_map.clear();
        case_values_map.extend_from_slice(case_values_right);
    } else if right_reg >= 0 {
        *switched_object = Some(local_expr(right_reg));
    }

    for i in 0..case_values_map.len() {
        if !outs[i].is_empty() {
            let mut exprs: Vec<ExprRef> = outs[i].iter().map(stmt_cond_expr).collect();
            exprs.push(case_values_map[i].clone());
            case_values_map[i] = Expr::new(ExprKind::Comma(exprs));
        }
    }
    CheckRegisterSides {
        case_values_map,
        left_reg,
        right_reg,
    }
}
