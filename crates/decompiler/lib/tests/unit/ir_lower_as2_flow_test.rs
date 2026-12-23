// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> ash-as2 AST lowering: operator/flow/misc forms print
//! through `ash_print::as2` matching the AS2 token printer.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_graph::ir::lower_as2::{body_source, expr_source};
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{
    BinOp, Body, Catch, Dialect, Expr, ExprKind, ExprRef, Lit, ObjectPair, Stmt, SwitchCase,
};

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

fn lit(kind: Lit) -> ExprRef {
    Expr::new(ExprKind::Lit(kind))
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
#[expect(clippy::too_many_lines, reason = "flow-form table kept in one test")]
fn lower_as2_flow_forms_match() {
    let ctx = ctx();
    let ret = Stmt::Return(Some(ident("x")));
    // if/else-if/else
    assert_body_matches(
        &ctx,
        vec![Stmt::If {
            cond: ident("a"),
            then_: vec![ret.clone()],
            els: vec![Stmt::If {
                cond: ident("b"),
                then_: vec![ret.clone()],
                els: vec![ret.clone()],
                decision_part: None,
                on_true_part: None,
                on_false_part: None,
            }],
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        }],
        "if (a) {\n    return x;\n} else if (b) {\n    return x;\n}\nelse {\n    return x;\n}",
    );
    // while with multi-item condition list
    assert_body_matches(
        &ctx,
        vec![Stmt::While {
            cond: vec![ident("a"), ident("b")],
            body: vec![ret.clone()],
            label: Some(1),
            line: 0,
            loop_id: 1,
        }],
        "loop1: while (a, b) {\n    return x;\n}",
    );
    // do-while
    assert_body_matches(
        &ctx,
        vec![Stmt::DoWhile {
            body: vec![ret.clone()],
            cond: vec![ident("a")],
            label: None,
            line: 0,
            loop_id: 2,
        }],
        "do {\n    return x;\n} while (a);",
    );
    // classic for with init/step lists
    assert_body_matches(
        &ctx,
        vec![Stmt::For {
            init: vec![ident("i = 0"), ident("j = 0")],
            cond: ident("i < 10"),
            step: vec![ident("i++")],
            body: vec![ret.clone()],
            label: None,
            line: 0,
            loop_id: 3,
        }],
        "for (i = 0,j = 0; i < 10; i++) {\n    return x;\n}",
    );
    // shared for-in
    assert_body_matches(
        &ctx,
        vec![Stmt::ForIn {
            each: false,
            expr: Expr::new(ExprKind::Binary {
                op: BinOp::In,
                left: ident("k"),
                right: ident("obj"),
                coerce_left: None,
                coerce_right: None,
            }),
            body: vec![ret.clone()],
            label: None,
            loop_id: 4,
        }],
        "for (k in obj) {\n    return x;\n}",
    );
    // switch: multi-value case + default
    assert_body_matches(
        &ctx,
        vec![Stmt::Switch {
            scrutinee: ident("v"),
            cases: vec![
                SwitchCase {
                    values: vec![
                        lit(Lit::Int(1, Rc::from("1"), false)),
                        lit(Lit::Int(2, Rc::from("2"), false)),
                    ],
                    body: vec![ret.clone()],
                },
                SwitchCase {
                    values: vec![Expr::new(ExprKind::Default)],
                    body: vec![ret.clone()],
                },
            ],
            label: None,
            loop_id: 5,
            additional_default_position: -1,
            additional_default_values: Vec::new(),
        }],
        "switch (v) {\n    case 1:\n    case 2:\n        return x;\n    default:\n        return x;\n}",
    );
    // try with typed + untyped catches and finally
    assert_body_matches(
        &ctx,
        vec![Stmt::Try {
            body: vec![ret.clone()],
            catches: vec![
                Catch {
                    var: "e".to_string(),
                    ty: "Error".to_string(),
                    body: vec![ret.clone()],
                },
                Catch {
                    var: "f".to_string(),
                    ty: String::new(),
                    body: vec![ret.clone()],
                },
            ],
            finally: Some(vec![ret.clone()]),
        }],
        "try {\n    return x;\n}\ncatch (e:Error) {\n    return x;\n}catch (f) {\n    return x;\n}\nfinally {\n    return x;\n}",
    );
    // with
    assert_body_matches(
        &ctx,
        vec![Stmt::With {
            target: ident("mc"),
            body: vec![ret],
        }],
        "with (mc) {\n    return x;\n}",
    );
}

#[test]
fn lower_as2_misc_forms_match() {
    let ctx = ctx();
    // conditional + comma operand
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::Conditional {
            cond: ident("a"),
            then_: Expr::new(ExprKind::Comma(vec![ident("b"), ident("c")])),
            else_: ident("d"),
        }))],
        "a ? (b, c) : d;",
    );
    // object/array literals
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::ObjectLit(vec![
            ObjectPair {
                name: ident("k"),
                value: lit(Lit::Int(1, Rc::from("1"), false)),
                name_paren: false,
            },
            ObjectPair {
                name: lit(Lit::Str(Rc::from("s p"))),
                value: ident("v"),
                name_paren: false,
            },
        ])))],
        "{k: 1, \"s p\": v};",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::ArrayLit(vec![
            ident("a"),
            lit(Lit::Bool(true)),
        ])))],
        "[a, true];",
    );
    // computed member + call method + new
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::Index {
            base: ident("arr"),
            index: lit(Lit::Int(0, Rc::from("0"), false)),
        }))],
        "arr[0];",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::CallMethod {
            receiver: ident("obj"),
            method: Rc::from("meth"),
            args: vec![ident("a")],
        }))],
        "obj.meth(a);",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::New {
            callee: ident("Thing"),
            args: vec![ident("a")],
        }))],
        "new Thing(a);",
    );
    // delete / typeof delete target
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::Delete {
            target: ident("obj.x"),
        }))],
        "delete obj.x;",
    );
    // temp declaration (AS2 header has no type)
    assert_body_matches(
        &ctx,
        vec![Stmt::TempDecl {
            index: 3,
            header: Rc::from("var _temp_3 = "),
            value: ident("v"),
        }],
        "var _temp_3 = v;",
    );
    // getvariable bare name
    assert_eq!(
        expr_source(
            &ctx,
            &Expr::new(ExprKind::GetVariable {
                name: ident("myVar"),
                computed: None,
            })
        ),
        "myVar"
    );
    // push/pop pseudo statements
    assert_body_matches(
        &ctx,
        vec![Stmt::Push {
            value: Some(ident("v")),
            as_comment: false,
        }],
        "§§push(v);",
    );
    assert_body_matches(&ctx, vec![Stmt::Pop(None, 0)], "§§pop();");
}
