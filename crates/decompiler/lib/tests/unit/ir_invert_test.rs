// SPDX-License-Identifier: LGPL-3.0-or-later
//! Negated-comparison simplification
//! (`final_process::avm2::invert`): `!(a >= b)` flips to
//! `a < b` only when both operands are provably integral
//! (no NaN can arise); Number/untyped operands keep the
//! negated form. Equality flips are exact for all operands.

use ffdec_graph::ir::final_process::avm2::invert::simplify_negated_comparisons;
use ffdec_graph::ir::{BinOp, Expr, ExprKind, ExprRef, Lit, Stmt, TypeExpr};
use std::rc::Rc;

fn local(reg: i32, ty: Option<&str>) -> ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: ty.map(TypeExpr::new),
        declared_ty: None,
    })
}

fn number_local(reg: i32) -> ExprRef {
    local(reg, Some("Number"))
}

fn not_expr(operand: ExprRef) -> ExprRef {
    Expr::new(ExprKind::Unary {
        op: ffdec_graph::ir::UnOp::Not,
        operand,
        ty: None,
    })
}

fn binary(op: BinOp, left: ExprRef, right: ExprRef) -> ExprRef {
    Expr::new(ExprKind::Binary {
        op,
        left,
        right,
        coerce_left: None,
        coerce_right: None,
    })
}

fn while_with(cond: ExprRef) -> Vec<Stmt> {
    vec![Stmt::While {
        cond: vec![cond],
        body: Vec::new(),
        label: None,
        line: 0,
        loop_id: 1,
    }]
}

fn cond_op(list: &[Stmt]) -> Option<BinOp> {
    let Stmt::While { cond, .. } = &list[0] else {
        return None;
    };
    match &cond[0].kind {
        ExprKind::Binary { op, .. } => Some(*op),
        _ => None,
    }
}

#[test]
fn int_operands_flip_relational_negation() {
    // `while (!(a >= b))` with uint locals -> `while (a < b)`.
    let mut list = while_with(not_expr(binary(
        BinOp::Ge,
        local(3, Some("uint")),
        local(4, Some("uint")),
    )));
    simplify_negated_comparisons(&mut list);
    assert_eq!(cond_op(&list), Some(BinOp::Lt));
}

#[test]
fn number_operands_keep_negation() {
    // NaN caveat: `!(a >= b)` differs from `a < b` for
    // Number operands, so the negated form stays.
    let mut list = while_with(not_expr(binary(
        BinOp::Ge,
        number_local(3),
        number_local(4),
    )));
    simplify_negated_comparisons(&mut list);
    assert_eq!(cond_op(&list), None);
    let Stmt::While { cond, .. } = &list[0] else {
        panic!("expected While");
    };
    assert!(matches!(
        &cond[0].kind,
        ExprKind::Unary {
            op: ffdec_graph::ir::UnOp::Not,
            ..
        }
    ));
}

#[test]
fn untyped_operands_keep_negation_but_equality_flips() {
    let mut list = while_with(not_expr(binary(BinOp::Lt, local(3, None), local(4, None))));
    simplify_negated_comparisons(&mut list);
    assert_eq!(cond_op(&list), None);

    // Equality inversion is exact even for untyped operands.
    let mut list = while_with(not_expr(binary(
        BinOp::Eq,
        local(3, None),
        Expr::new(ExprKind::Lit(Lit::Int(0, Rc::from("0"), false))),
    )));
    simplify_negated_comparisons(&mut list);
    assert_eq!(cond_op(&list), Some(BinOp::Neq));
}

#[test]
fn literal_int_operand_flips() {
    let mut list = while_with(not_expr(binary(
        BinOp::Le,
        local(3, Some("int")),
        Expr::new(ExprKind::Lit(Lit::Int(10, Rc::from("10"), false))),
    )));
    simplify_negated_comparisons(&mut list);
    assert_eq!(cond_op(&list), Some(BinOp::Gt));
}
