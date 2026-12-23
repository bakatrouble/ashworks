// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> asc AST lowering: flow-control statements.

use std::rc::Rc;

use ffdec_graph::ir::lower::stmt_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{BinOp, Catch, Expr, ExprKind, Lit, Stmt, SwitchCase};

fn ident(name: &str) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(name),
        name: None,
        namespace: None,
    })
}

fn int_lit(v: i32) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Int(v, Rc::from(v.to_string()), false)))
}

fn expr_stmt(value: ffdec_graph::ir::ExprRef) -> Stmt {
    Stmt::Expr(value)
}

#[test]
fn lower_if_else_if_chain() {
    let ctx = PrintCtx::empty();
    let stmt = Stmt::If {
        cond: ident("a"),
        then_: vec![expr_stmt(int_lit(1))],
        els: vec![Stmt::If {
            cond: ident("b"),
            then_: vec![expr_stmt(int_lit(2))],
            els: vec![],
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        }],
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("if (a) {"), "{source}");
    assert!(source.contains("} else if (b) {"), "{source}");
    assert!(source.contains("1;"), "{source}");
}

#[test]
fn lower_loops() {
    let ctx = PrintCtx::empty();
    // Labeled while with a two-item condition list.
    let stmt = Stmt::While {
        cond: vec![ident("a"), ident("b")],
        body: vec![Stmt::Break {
            label: Some(5),
            script_end_return: false,
            loop_id: 5,
        }],
        label: Some(5),
        line: 0,
        loop_id: 5,
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.starts_with("loop5: while ((a, b))"), "{source}");
    assert!(source.contains("break loop5;"), "{source}");
    // Classic for with init/step lists.
    let stmt = Stmt::For {
        init: vec![ident("i = 0")],
        cond: ident("i < 3"),
        step: vec![Expr::new(ExprKind::Unary {
            op: ffdec_graph::ir::UnOp::PostInc,
            operand: ident("i"),
            ty: None,
        })],
        body: vec![expr_stmt(ident("tick()"))],
        label: None,
        line: 0,
        loop_id: 1,
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("for (i = 0; i < 3; i++)"), "{source}");
    // For-in over the `in` binary form.
    let stmt = Stmt::ForIn {
        each: true,
        expr: Expr::new(ExprKind::Binary {
            op: BinOp::In,
            left: ident("k"),
            right: ident("obj"),
            coerce_left: None,
            coerce_right: None,
        }),
        body: vec![],
        label: None,
        loop_id: 2,
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("for each (k in obj)"), "{source}");
}

#[test]
fn lower_switch_and_try() {
    let ctx = PrintCtx::empty();
    let stmt = Stmt::Switch {
        scrutinee: ident("v"),
        cases: vec![
            SwitchCase {
                values: vec![int_lit(1), int_lit(2)],
                body: vec![expr_stmt(ident("one()"))],
            },
            SwitchCase {
                values: vec![Expr::new(ExprKind::Default)],
                body: vec![expr_stmt(ident("other()"))],
            },
        ],
        label: None,
        loop_id: 0,
        additional_default_position: -1,
        additional_default_values: vec![],
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("case 1:"), "{source}");
    assert!(source.contains("case 2:"), "{source}");
    assert!(source.contains("default:"), "{source}");
    assert_eq!(source.matches("one()").count(), 1, "{source}");
    // Try/catch/finally.
    let stmt = Stmt::Try {
        body: vec![expr_stmt(ident("risky()"))],
        catches: vec![Catch {
            var: "e".to_string(),
            ty: "Error".to_string(),
            body: vec![expr_stmt(ident("handle(e)"))],
        }],
        finally: Some(vec![expr_stmt(ident("cleanup()"))]),
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("try {"), "{source}");
    assert!(source.contains("catch (e: Error)"), "{source}");
    assert!(source.contains("finally {"), "{source}");
}
