// SPDX-License-Identifier: LGPL-3.0-or-later
//! Comma-sequence loop-header restructuring
//! (`final_process::avm2::comma`): synthesized bodies of the
//! shapes legacy loop recognition emitted — an empty
//! do-body with the assignment folded into a comma
//! condition, and a for-step comma sequence — restructured
//! the way the reference decompiler prints them.

use std::rc::Rc;

use ffdec_graph::ir::final_process::avm2::comma::lift_comma_headers;
use ffdec_graph::ir::{BinOp, Expr, ExprKind, ExprRef, Lit, Stmt};

fn local(reg: i32) -> ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: None,
        declared_ty: None,
    })
}

fn assign_local(reg: i32) -> ExprRef {
    Expr::new(ExprKind::AssignLocal {
        reg,
        value: Some(Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("7"), false)))),
        compound_op: None,
        compound_value: None,
        ty: None,
        hide_value: false,
        declared_ty: None,
    })
}

fn eq(left: ExprRef, right: ExprRef) -> ExprRef {
    Expr::new(ExprKind::Binary {
        op: BinOp::Eq,
        left,
        right,
        coerce_left: None,
        coerce_right: None,
    })
}

#[test]
fn do_while_comma_condition_becomes_while_true_break() {
    // `do { } while (_loc4_, (_loc4_ = 7) == _loc5_)` — the
    // pure prefix read drops out, the assignment comparison
    // becomes the break guard.
    let cond = Expr::new(ExprKind::Comma(vec![
        local(4),
        eq(assign_local(4), local(5)),
    ]));
    let mut list = vec![Stmt::DoWhile {
        body: Vec::new(),
        cond: vec![cond],
        label: None,
        line: 0,
        loop_id: 3,
    }];
    lift_comma_headers(&mut list);
    let Stmt::While {
        cond,
        body,
        loop_id,
        ..
    } = &list[0]
    else {
        panic!("expected While, got {:?}", list[0]);
    };
    assert_eq!(*loop_id, 3);
    assert!(matches!(
        cond.first().map(|e| &e.kind),
        Some(ExprKind::Lit(Lit::Bool(true)))
    ));
    assert_eq!(body.len(), 1, "pure prefix dropped, only the guard remains");
    let Stmt::If {
        cond: guard, then_, ..
    } = &body[0]
    else {
        panic!("expected If guard, got {:?}", body[0]);
    };
    assert!(matches!(
        &guard.kind,
        ExprKind::Unary {
            op: ffdec_graph::ir::UnOp::Not,
            ..
        }
    ));
    assert!(matches!(&then_[0], Stmt::Break { loop_id: 3, .. }));
}

#[test]
fn for_comma_step_becomes_while_with_step_on_continue() {
    // `for (; c; a, b) { continue; }` — the step items run at
    // the body end and before the continue.
    let step_a = assign_local(1);
    let step_b = assign_local(2);
    let mut list = vec![Stmt::For {
        init: Vec::new(),
        cond: local(0),
        step: vec![step_a.clone(), step_b.clone()],
        body: vec![
            Stmt::Expr(local(9)),
            Stmt::Continue {
                label: None,
                loop_id: 9,
            },
        ],
        label: None,
        line: 0,
        loop_id: 9,
    }];
    lift_comma_headers(&mut list);
    let Stmt::While { body, loop_id, .. } = &list[0] else {
        panic!("expected While, got {:?}", list[0]);
    };
    assert_eq!(*loop_id, 9);
    assert_eq!(body.len(), 6, "body + retargeted continue + step tail");
    let is_step =
        |stmt: &Stmt, step: &ExprRef| matches!(stmt, Stmt::Expr(e) if e.kind == step.kind);
    assert!(is_step(&body[1], &step_a) && is_step(&body[4], &step_a));
    assert!(is_step(&body[2], &step_b) && is_step(&body[5], &step_b));
    assert!(matches!(&body[3], Stmt::Continue { loop_id: 9, .. }));
}
