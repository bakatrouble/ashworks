// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> ash-as2 AST lowering: hand-built AS2 bodies print
//! through `ash_print::as2` matching the AS2 token printer
//! (byte-identical or whitespace-only differences).

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_graph::ir::lower_as2::body_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{
    As2ClassMember, As2ClassMemberKind, BinOp, Body, Dialect, Expr, ExprKind, ExprRef, Lit, Stmt,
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
fn lower_as2_literals_match_token_printer() {
    let ctx = ctx();
    let cases: Vec<ExprKind> = vec![
        ExprKind::Lit(Lit::Null),
        ExprKind::Lit(Lit::Undefined),
        ExprKind::Lit(Lit::Bool(true)),
        ExprKind::Lit(Lit::Bool(false)),
        ExprKind::Lit(Lit::Int(42, Rc::from("42"), false)),
        ExprKind::Lit(Lit::Int(7, Rc::from("0x7"), false)),
        ExprKind::Lit(Lit::Number(1.5)),
        ExprKind::Lit(Lit::Float(2.5)),
        ExprKind::Lit(Lit::Decimal(Rc::from("3.25"))),
        ExprKind::Lit(Lit::Str(Rc::from("hi \"x\" \n"))),
        ExprKind::Lit(Lit::NaN),
        ExprKind::Lit(Lit::DecimalNaN),
        ExprKind::Lit(Lit::Float4([1.0, 2.0, 3.0, 4.0])),
    ];
    for (kind, expected) in cases.into_iter().zip([
        "null;",
        "undefined;",
        "true;",
        "false;",
        "42;",
        "0x7;",
        "1.5;",
        "2.5f;",
        "3.25;",
        "\"hi \\\"x\\\" \\n\";",
        "NaN;",
        "NaN;",
        "float4(1f, 2f, 3f, 4f);",
    ]) {
        let expr = Expr::new(kind);
        assert_body_matches(&ctx, vec![Stmt::Expr(expr)], expected);
    }
}

#[test]
fn lower_as2_store_and_var_forms_match() {
    let ctx = ctx();
    let store = |define: bool, temporary: bool, hide: bool, value: Option<ExprRef>| {
        Stmt::Expr(Expr::new(ExprKind::As2Store {
            name: Rc::from("x"),
            define,
            temporary,
            hide_value: hide,
            value,
            compound: None,
            compound_value: None,
        }))
    };
    assert_body_matches(
        &ctx,
        vec![store(
            true,
            false,
            false,
            Some(lit(Lit::Int(1, Rc::from("1"), false))),
        )],
        "var x = 1;",
    );
    assert_body_matches(
        &ctx,
        vec![store(true, false, true, Some(lit(Lit::Undefined)))],
        "var x;",
    );
    assert_body_matches(
        &ctx,
        vec![store(false, false, false, Some(ident("y")))],
        "x = y;",
    );
    assert_body_matches(
        &ctx,
        vec![store(false, true, false, Some(ident("y")))],
        "y;",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::As2Store {
            name: Rc::from("x"),
            define: false,
            temporary: false,
            hide_value: false,
            value: None,
            compound: Some(Rc::from("+")),
            compound_value: Some(lit(Lit::Int(2, Rc::from("2"), false))),
        }))],
        "x += 2;",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::As2VarDecl {
            name: ident("z"),
            value: Some(lit(Lit::Bool(true))),
        }))],
        "var z = true;",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::As2VarDecl {
            name: ident("z"),
            value: None,
        }))],
        "var z;",
    );
}

#[test]
fn lower_as2_function_class_interface_match() {
    let ctx = ctx();
    let func = |name: Option<&str>, getter: bool, setter: bool| {
        Stmt::Expr(Expr::new(ExprKind::As2Function {
            name: name.map(Rc::from),
            getter,
            setter,
            params: vec![Rc::from("a"), Rc::from("b")],
            body: vec![
                Stmt::Return(Some(ident("a"))),
                Stmt::Expr(Expr::new(ExprKind::As2VarDecl {
                    name: ident("q"),
                    value: None,
                })),
            ],
        }))
    };
    assert_body_matches(
        &ctx,
        vec![func(Some("f"), false, false)],
        "function f(a, b) {\n    return a;\n    var q;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![func(None, false, false)],
        "function(a, b) {\n    return a;\n    var q;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![func(Some("g"), true, false)],
        "function get g(a, b) {\n    return a;\n    var q;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![func(Some("s"), false, true)],
        "function set s(a, b) {\n    return a;\n    var q;\n}",
    );

    let member_func = Expr::new(ExprKind::As2Function {
        name: Some(Rc::from("run")),
        getter: false,
        setter: false,
        params: Vec::new(),
        body: vec![Stmt::Return(None)],
    });
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::As2Class {
            name: ident("MyClass"),
            extends: Some(ident("Base")),
            implements: vec![ident("I1"), ident("I2")],
            members: vec![
                As2ClassMember {
                    static_: true,
                    kind: As2ClassMemberKind::Function(member_func),
                },
                As2ClassMember {
                    static_: false,
                    kind: As2ClassMemberKind::Var(Rc::from("field")),
                },
            ],
            uninitialized: vec![Rc::from("later")],
        }))],
        "class MyClass extends Base implements I1, I2 {\n    static function run() {\n        return;\n    }\n    var field;\n    var later;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::Expr(Expr::new(ExprKind::As2Interface {
            name: ident("IFace"),
            supers: vec![ident("A"), ident("B")],
        }))],
        "interface IFace extends A, B {}",
    );
    // `#strict` has no ash-as2 node; the Placeholder statement
    // gains the canonical `;` (formatting-only divergence).
    let strict_body = body(vec![Stmt::Expr(Expr::new(ExprKind::As2StrictMode {
        mode: 1,
    }))]);
    assert_eq!(body_source(&ctx, &strict_body), "#strict;");
    // Same canonical-`;` divergence for the pseudo form
    // (the token printer suppresses it for strict-mode).
    let strict_alt_body = body(vec![Stmt::Expr(Expr::new(ExprKind::As2StrictMode {
        mode: 2,
    }))]);
    assert_eq!(body_source(&ctx, &strict_alt_body), "§§strict(2);");
}

#[test]
fn lower_as2_only_statements_match() {
    let ctx = ctx();
    let ret = Stmt::Return(Some(lit(Lit::Int(1, Rc::from("1"), false))));
    assert_body_matches(
        &ctx,
        vec![Stmt::As2ForIn {
            define: true,
            variable: Some(ident("k")),
            obj: ident("obj"),
            body: vec![ret.clone()],
            label: Some(3),
        }],
        "loop3: for (var k in obj) {\n    return 1;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::As2ForIn {
            define: false,
            variable: Some(ident("k")),
            obj: Expr::new(ExprKind::Binary {
                op: BinOp::Add,
                left: ident("a"),
                right: ident("b"),
                coerce_left: None,
                coerce_right: None,
            }),
            body: vec![ret.clone()],
            label: None,
        }],
        "for (k in (a + b)) {\n    return 1;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::As2IfFrameLoaded {
            frame: lit(Lit::Int(5, Rc::from("5"), false)),
            body: vec![ret.clone()],
            store_size: Some(12),
        }],
        "ifFrameLoaded (5) {\n    return 1;\n}",
    );
    assert_body_matches(
        &ctx,
        vec![Stmt::As2TellTarget {
            target: ident("_root.mc"),
            body: vec![ret],
        }],
        "tellTarget (_root.mc) {\n    return 1;\n}",
    );
}

#[test]
fn lower_as2_canonical_formatting_diffs_are_documented() {
    // Forms where the ash-as2 printer's canonical output
    // differs from the genco token layout by formatting only
    // (recorded rationale: semicolons/braces are canonical in
    // the AST printer; the corpus gate counts occurrences).
    let ctx = ctx();
    let ret = Stmt::Return(Some(ident("x")));
    // Bare block: token printer appends `;`, AST block has none.
    let block_body = body(vec![Stmt::Block(vec![ret.clone()])]);
    assert_eq!(normalize_ws(&body_source(&ctx, &block_body)), "{returnx;}");
    // Label-with-empty-body prints `name: ;`.
    let label_body = body(vec![Stmt::Label(Rc::from("here"))]);
    assert_eq!(normalize_ws(&body_source(&ctx, &label_body)), "here:;");
    // Line comment: the Placeholder statement `;` lands inside it.
    let comment_body = body(vec![Stmt::Comment(Rc::from(" note"))]);
    assert_eq!(normalize_ws(&body_source(&ctx, &comment_body)), "//note;");
    // Goto with label+body: AST braces the labeled block.
    let goto_body = body(vec![Stmt::Goto {
        label: Some(Rc::from("dest")),
        body: Some(vec![ret]),
    }]);
    assert_eq!(
        normalize_ws(&body_source(&ctx, &goto_body)),
        "dest:{returnx;}"
    );
}
