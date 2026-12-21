// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> ash-as2 AST lowering: operator forms print
//! through `ash_print::as2` matching the AS2 token printer.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::ir::lower_as2::body_source;
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::{BinOp, Body, Dialect, Expr, ExprKind, ExprRef, Stmt, UnOp};

fn ctx() -> PrintCtx {
    let mut ctx = PrintCtx::empty();
    ctx.dialect = Dialect::As2;
    ctx.reg_names = HashMap::from([(1, "loc1".to_string()), (2, "loc2".to_string())]);
    ctx
}

fn ident(name: &str) -> ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(name),
        name: None,
        namespace: None,
    })
}

fn body(stmts: Vec<Stmt>) -> Body {
    Body {
        stmts,
        dialect: Dialect::As2,
        temp_declarations: std::collections::HashSet::new(),
    }
}

/// Whitespace-insensitive form (string contents kept).
fn normalize_ws(text: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

fn assert_body_matches(ctx: &PrintCtx, stmts: Vec<Stmt>, expected: &str) {
    let body = body(stmts);
    let new = body_source(ctx, &body);
    assert_eq!(
        normalize_ws(expected),
        normalize_ws(&new),
        "expected={expected:?} new={new:?}"
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "operator table kept in one test")]
fn lower_as2_operator_forms_match() {
    let ctx = ctx();
    for (op, expected) in [
        BinOp::Add,
        BinOp::StringAdd,
        BinOp::Sub,
        BinOp::Mul,
        BinOp::Div,
        BinOp::Mod,
        BinOp::LShift,
        BinOp::RShift,
        BinOp::URShift,
        BinOp::BitAnd,
        BinOp::BitOr,
        BinOp::BitXor,
        BinOp::Eq,
        BinOp::StrictEq,
        BinOp::Neq,
        BinOp::StrictNeq,
        BinOp::Lt,
        BinOp::Le,
        BinOp::Gt,
        BinOp::Ge,
        BinOp::And,
        BinOp::Or,
        BinOp::As2And,
        BinOp::As2Or,
        BinOp::InstanceOf,
    ]
    .into_iter()
    .zip([
        "a * b + c;",
        "a * b add c;",
        "a * b - c;",
        "a * b * c;",
        "a * b / c;",
        "a * b % c;",
        "a * b << c;",
        "a * b >> c;",
        "a * b >>> c;",
        "a * b & c;",
        "a * b | c;",
        "a * b ^ c;",
        "a * b == c;",
        "a * b === c;",
        "a * b != c;",
        "a * b !== c;",
        "a * b < c;",
        "a * b <= c;",
        "a * b > c;",
        "a * b >= c;",
        "a * b && c;",
        "a * b || c;",
        "a * b and c;",
        "a * b or c;",
        "a * b instanceof c;",
    ]) {
        assert_body_matches(
            &ctx,
            vec![Stmt::Expr(Expr::new(ExprKind::Binary {
                op,
                left: Expr::new(ExprKind::Binary {
                    op: BinOp::Mul,
                    left: ident("a"),
                    right: ident("b"),
                    coerce_left: None,
                    coerce_right: None,
                }),
                right: ident("c"),
                coerce_left: None,
                coerce_right: None,
            }))],
            expected,
        );
    }
    for (op, expected) in [
        UnOp::Neg,
        UnOp::Plus,
        UnOp::Not,
        UnOp::BitNot,
        UnOp::TypeOf,
        UnOp::PreInc,
        UnOp::PreDec,
        UnOp::PostInc,
        UnOp::PostDec,
    ]
    .into_iter()
    .zip([
        "-(a + b);",
        "+(a + b);",
        "!(a + b);",
        "~(a + b);",
        "typeof (a + b);",
        "++(a + b);",
        "--(a + b);",
        "a + b++;",
        "a + b--;",
    ]) {
        assert_body_matches(
            &ctx,
            vec![Stmt::Expr(Expr::new(ExprKind::Unary {
                op,
                operand: Expr::new(ExprKind::Binary {
                    op: BinOp::Add,
                    left: ident("a"),
                    right: ident("b"),
                    coerce_left: None,
                    coerce_right: None,
                }),
                ty: None,
            }))],
            expected,
        );
    }
}
