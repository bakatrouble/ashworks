// SPDX-License-Identifier: LGPL-3.0-or-later
//! Negated-comparison simplification in condition
//! positions: `!(a >= b)` prints as `a < b` when both
//! operands are provably integral (int/uint-typed locals,
//! slots, members, literals, or integral arithmetic over
//! them), where no NaN can arise and the flipped operator
//! is exact. Equality flips (`!(a == b)` -> `a != b`) are
//! exact for every operand, NaN included. Unknown /
//! Number / untyped operands keep the `!(...)` form.

use std::rc::Rc;

use crate::graph::ir::{BinOp, Expr, ExprKind, ExprRef, Lit, Stmt, TypeExpr};

fn is_int_ty(ty: Option<&TypeExpr>) -> bool {
    matches!(ty.map(|t| t.name.as_ref()), Some("int" | "uint"))
}

/// Whether the expression is provably a finite integer
/// (never NaN/undefined): int/uint-typed locals, slots and
/// members, integer literals, and integral arithmetic
/// (including bitwise ops, which always produce int32)
/// over provable operands.
fn provably_int(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Lit(Lit::Int(..)) => true,
        ExprKind::Local {
            ty, declared_ty, ..
        }
        | ExprKind::Slot {
            ty, declared_ty, ..
        }
        | ExprKind::AssignLocal {
            ty, declared_ty, ..
        } => is_int_ty(ty.as_ref()) || is_int_ty(declared_ty.as_ref()),
        ExprKind::Member { ty, .. } => is_int_ty(ty.as_ref()),
        ExprKind::Binary {
            op, left, right, ..
        } => {
            matches!(
                op,
                BinOp::Add
                    | BinOp::Sub
                    | BinOp::Mul
                    | BinOp::BitAnd
                    | BinOp::BitOr
                    | BinOp::BitXor
                    | BinOp::LShift
                    | BinOp::RShift
                    | BinOp::URShift
            ) && provably_int(left)
                && provably_int(right)
        }
        ExprKind::Unary {
            op: crate::graph::ir::UnOp::Neg | crate::graph::ir::UnOp::BitNot,
            operand,
            ..
        } => provably_int(operand),
        ExprKind::Paren(inner) => provably_int(inner),
        _ => false,
    }
}

fn flipped(op: BinOp) -> Option<BinOp> {
    Some(match op {
        BinOp::Eq => BinOp::Neq,
        BinOp::Neq => BinOp::Eq,
        BinOp::StrictEq => BinOp::StrictNeq,
        BinOp::StrictNeq => BinOp::StrictEq,
        BinOp::Lt => BinOp::Ge,
        BinOp::Le => BinOp::Gt,
        BinOp::Gt => BinOp::Le,
        BinOp::Ge => BinOp::Lt,
        _ => return None,
    })
}

fn is_boolean_produced(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Lit(Lit::Bool(_))
        | ExprKind::Unary {
            op: crate::graph::ir::UnOp::Not,
            ..
        } => true,
        ExprKind::Binary { op, .. } => matches!(
            op,
            BinOp::Eq
                | BinOp::Neq
                | BinOp::StrictEq
                | BinOp::StrictNeq
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
                | BinOp::And
                | BinOp::Or
        ),
        ExprKind::Paren(inner) => is_boolean_produced(inner),
        _ => false,
    }
}

/// Simplify negated comparisons (and nested negations
/// under `&&`/`||`/parens) in one expression. Returns the
/// input `Rc` unchanged when nothing fires.
fn simplify(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Unary {
            op: crate::graph::ir::UnOp::Not,
            operand,
            ..
        } => {
            let inner = simplify(operand);
            match &inner.kind {
                ExprKind::Binary {
                    op,
                    left,
                    right,
                    coerce_left,
                    coerce_right,
                } => {
                    if let Some(flipped_op) = flipped(*op) {
                        let relational =
                            matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                        if !relational || (provably_int(left) && provably_int(right)) {
                            return Expr::at(
                                ExprKind::Binary {
                                    op: flipped_op,
                                    left: left.clone(),
                                    right: right.clone(),
                                    coerce_left: coerce_left.clone(),
                                    coerce_right: coerce_right.clone(),
                                },
                                expr.line,
                            );
                        }
                    }
                }
                ExprKind::Unary {
                    op: crate::graph::ir::UnOp::Not,
                    operand: innermost,
                    ..
                } if is_boolean_produced(innermost) => {
                    return innermost.clone();
                }
                _ => {}
            }
            if Rc::ptr_eq(&inner, operand) {
                expr.clone()
            } else {
                Expr::at(
                    ExprKind::Unary {
                        op: crate::graph::ir::UnOp::Not,
                        operand: inner,
                        ty: None,
                    },
                    expr.line,
                )
            }
        }
        ExprKind::Binary {
            op,
            left,
            right,
            coerce_left,
            coerce_right,
        } if matches!(op, BinOp::And | BinOp::Or) => {
            let left2 = simplify(left);
            let right2 = simplify(right);
            if Rc::ptr_eq(&left2, left) && Rc::ptr_eq(&right2, right) {
                expr.clone()
            } else {
                Expr::at(
                    ExprKind::Binary {
                        op: *op,
                        left: left2,
                        right: right2,
                        coerce_left: coerce_left.clone(),
                        coerce_right: coerce_right.clone(),
                    },
                    expr.line,
                )
            }
        }
        ExprKind::Paren(inner) => {
            let inner2 = simplify(inner);
            if Rc::ptr_eq(&inner2, inner) {
                expr.clone()
            } else {
                Expr::at(ExprKind::Paren(inner2), expr.line)
            }
        }
        _ => expr.clone(),
    }
}

fn simplify_list(list: &mut [Stmt]) {
    for stmt in list.iter_mut() {
        match stmt {
            Stmt::While { cond, .. }
            | Stmt::UniversalLoop { cond, .. }
            | Stmt::DoWhile { cond, .. } => {
                for item in cond.iter_mut() {
                    *item = simplify(item);
                }
            }
            Stmt::If { cond, .. } | Stmt::For { cond, .. } => {
                *cond = simplify(cond);
            }
            _ => {}
        }
        for sub in stmt.subs_mut() {
            simplify_list(sub);
        }
    }
}

/// One list: simplify negated comparisons in condition
/// positions (nested lists recurse).
pub fn simplify_negated_comparisons(list: &mut [Stmt]) {
    simplify_list(list);
}
