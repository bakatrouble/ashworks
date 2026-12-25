// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pop resolution across a stack-neutral statement (an inline E4X
//! filter loop between a spilled receiver and its call).

use std::rc::Rc;

use ffdec_graph::ir::resolve_pops::resolve_pops_after_exit_ifs;
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

fn name(text: &str) -> ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(text),
        name: None,
        namespace: None,
    })
}

fn call_on_pop(order: i64) -> Stmt {
    Stmt::Expr(Expr::new(ExprKind::Member {
        base: Some(Expr::new(ExprKind::Pop(None, order))),
        display: Rc::from("addChangeEvents"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    }))
}

fn push(value: ExprRef) -> Stmt {
    Stmt::Push {
        value: Some(value),
        as_comment: false,
    }
}

#[test]
fn position_independent_push_resolves_across_a_neutral_statement() {
    let find = Expr::new(ExprKind::FindProperty {
        name: name("addChangeEvents"),
    });
    let neutral = Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(true))));
    let mut list = vec![push(find), neutral, call_on_pop(7)];
    resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 2, "push consumed: {list:?}");
}

#[test]
fn value_dependent_push_stays_before_a_neutral_statement() {
    let value = name("featureID");
    let neutral = Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Bool(true))));
    let mut list = vec![push(value), neutral, call_on_pop(7)];
    resolve_pops_after_exit_ifs(&mut list);
    assert_eq!(list.len(), 3, "push kept: {list:?}");
}
