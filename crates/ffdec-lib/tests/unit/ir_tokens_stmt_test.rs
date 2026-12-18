// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-275 S3 genco-as3 token statement printer checks.

use std::rc::Rc;

use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::print_stmt::{print_block, print_body};
use ffdec_lib::ir::tokens::{block_tokens, body_tokens};
use ffdec_lib::ir::{BinOp, Body, Catch, Dialect, Expr, ExprKind, Lit, Stmt, SwitchCase};

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ;", ";")
        .replace(" ,", ",")
        .replace(" )", ")")
        .replace("( ", "(")
}

#[allow(clippy::expect_used, reason = "test assertion helper")]
fn assert_body(ctx: &PrintCtx, body: &Body, label: &str) {
    let mut old = GraphTextWriter::new();
    print_body(ctx, &mut old, body);
    let new = body_tokens(ctx, body).to_string().expect("genco format");
    assert_eq!(
        normalize(old.as_str()),
        normalize(&new),
        "{label}: old={} new={}",
        old.as_str(),
        new
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "statement-kind matrix for the token printer"
)]
fn genco_stmt_tokens_match_printer_for_all_statement_kinds() {
    let ld = LocalData::new();
    let ctx = PrintCtx::from_local_data(&ld, Dialect::As3);
    let int1 = Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false)));
    let local = Expr::new(ExprKind::Local {
        reg: 2,
        computed: None,
        ty: None,
    });
    let name = Expr::new(ExprKind::NameExpr {
        text: Rc::from("foo"),
        name: None,
        namespace: None,
    });
    let member = Expr::new(ExprKind::Member {
        base: Some(local.clone()),
        display: Rc::from("bar"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
    });
    let slot = Expr::new(ExprKind::Slot {
        display: Rc::from("foo"),
        scope: None,
        ty: None,
    });
    let add = Expr::new(ExprKind::Binary {
        op: BinOp::Add,
        left: local.clone(),
        right: int1.clone(),
        coerce_left: None,
        coerce_right: None,
    });
    let empty_expr = Expr::new(ExprKind::Empty);
    let stmts = vec![
        Stmt::Expr(add.clone()),
        Stmt::Expr(empty_expr.clone()),
        Stmt::AssignLocal {
            reg: 2,
            value: Some(local.clone()),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: false,
        },
        Stmt::AssignLocal {
            reg: 3,
            value: None,
            compound_op: Some(Rc::from("-")),
            compound_value: Some(int1.clone()),
            ty: None,
            hide_value: false,
        },
        Stmt::AssignLocal {
            reg: 4,
            value: Some(local.clone()),
            compound_op: None,
            compound_value: None,
            ty: None,
            hide_value: true,
        },
        Stmt::Assign {
            target: member.clone(),
            value: Some(local.clone()),
            compound: None,
            ty: None,
        },
        Stmt::Assign {
            target: member.clone(),
            value: Some(int1.clone()),
            compound: Some(Rc::from("+")),
            ty: None,
        },
        Stmt::Assign {
            target: slot,
            value: Some(name.clone()),
            compound: None,
            ty: None,
        },
        Stmt::TempDecl {
            header: Rc::from("var _temp_1:* = "),
            value: local.clone(),
        },
        Stmt::TempAssign {
            index: 1,
            value: Some(int1.clone()),
        },
        Stmt::If {
            cond: local.clone(),
            then_: vec![Stmt::Expr(local.clone())],
            els: vec![Stmt::If {
                cond: int1.clone(),
                then_: vec![Stmt::Throw(local.clone())],
                els: vec![],
            }],
        },
        Stmt::While {
            cond: vec![local.clone(), empty_expr.clone(), int1.clone()],
            body: vec![Stmt::Break {
                label: Some(1),
                script_end_return: false,
            }],
            label: Some(2),
        },
        Stmt::DoWhile {
            body: vec![Stmt::Continue { label: Some(3) }],
            cond: vec![local.clone()],
            label: Some(4),
        },
        Stmt::For {
            init: vec![local.clone(), empty_expr.clone(), int1.clone()],
            cond: local.clone(),
            step: vec![int1.clone(), empty_expr.clone()],
            body: vec![Stmt::Comment(Rc::from("step body"))],
            label: Some(5),
        },
        Stmt::ForIn {
            each: true,
            expr: add.clone(),
            body: vec![Stmt::Expr(local.clone())],
            label: Some(6),
        },
        Stmt::ForIn {
            each: false,
            expr: add.clone(),
            body: vec![],
            label: None,
        },
        Stmt::Switch {
            scrutinee: local.clone(),
            cases: vec![
                SwitchCase {
                    values: vec![int1.clone(), Expr::new(ExprKind::Default)],
                    body: vec![Stmt::Expr(local.clone()), Stmt::Empty],
                },
                SwitchCase {
                    values: vec![int1.clone()],
                    body: vec![],
                },
            ],
            label: Some(7),
        },
        Stmt::Try {
            body: vec![Stmt::Expr(local.clone())],
            catches: vec![Catch {
                var: "e".to_owned(),
                ty: "Error".to_owned(),
                body: vec![Stmt::Throw(local.clone())],
            }],
            finally: Some(vec![Stmt::Expr(int1.clone())]),
        },
        Stmt::Try {
            body: vec![],
            catches: vec![],
            finally: None,
        },
        Stmt::With {
            target: member.clone(),
            body: vec![Stmt::Expr(local.clone())],
        },
        Stmt::Return(Some(local.clone())),
        Stmt::Return(None),
        Stmt::Throw(local.clone()),
        Stmt::Break {
            label: Some(8),
            script_end_return: false,
        },
        Stmt::Break {
            label: None,
            script_end_return: true,
        },
        Stmt::Label(Rc::from("done")),
        Stmt::Block(vec![Stmt::Expr(local.clone())]),
        Stmt::Empty,
        Stmt::Comment(Rc::from("comment")),
        Stmt::Text(Rc::from("raw text"), false),
        Stmt::Text(Rc::from("raw semi"), true),
        Stmt::Goto {
            label: Some(Rc::from("target")),
            body: Some(vec![Stmt::Expr(local.clone()), Stmt::Expr(int1.clone())]),
        },
        Stmt::Goto {
            label: Some(Rc::from("target")),
            body: None,
        },
        Stmt::Push {
            value: Some(local.clone()),
            as_comment: false,
        },
        Stmt::Push {
            value: None,
            as_comment: false,
        },
        Stmt::Push {
            value: Some(local.clone()),
            as_comment: true,
        },
        Stmt::Pop(None),
        Stmt::Pop(Some(member.clone())),
    ];
    let body = Body {
        stmts,
        dialect: Dialect::As3,
    };
    assert_body(&ctx, &body, "body");
    let mut old = GraphTextWriter::new();
    print_block(&ctx, &mut old, &body.stmts);
    let new = block_tokens(&ctx, &body.stmts)
        .to_string()
        .expect("genco format");
    assert_eq!(
        normalize(old.as_str()),
        normalize(&new),
        "block: old={} new={}",
        old.as_str(),
        new
    );
}
