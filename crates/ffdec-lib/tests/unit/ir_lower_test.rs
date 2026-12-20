// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> asc AST lowering: leaf/value/name forms print through
//! `ash-as3-print` identically to the token printer.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::ir::lower::{body_source, expr_source};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::tokens::{expr_tokens, tokens_to_string};
use ffdec_lib::ir::{Body, Expr, ExprKind, Lit, Stmt, TypeExpr};

fn ctx_with_reg(reg: i32, name: &str) -> PrintCtx {
    let mut ctx = PrintCtx::empty();
    ctx.reg_names.insert(reg, name.to_string());
    ctx
}

fn ident(name: &str) -> ffdec_lib::ir::ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(name),
        name: None,
        namespace: None,
    })
}

#[test]
fn lower_literals_match_token_printer() {
    let ctx = PrintCtx::empty();
    let cases: Vec<ExprKind> = vec![
        ExprKind::Lit(Lit::Null),
        ExprKind::Lit(Lit::Undefined),
        ExprKind::Lit(Lit::Bool(true)),
        ExprKind::Lit(Lit::Int(42, Rc::from("42"), false)),
        ExprKind::Lit(Lit::Number(1.5)),
        ExprKind::Lit(Lit::Float(2.5)),
        ExprKind::Lit(Lit::Decimal(Rc::from("3.25"))),
        ExprKind::Lit(Lit::Str(Rc::from("hi \"x\""))),
        ExprKind::Lit(Lit::NaN),
        ExprKind::Lit(Lit::DecimalNaN),
        ExprKind::Lit(Lit::Float4([1.0, 2.0, 3.0, 4.0])),
    ];
    for kind in cases {
        let expr = Expr::new(kind);
        let lowered = expr_source(&ctx, &expr);
        let token_text = tokens_to_string(&expr_tokens(&ctx, &expr));
        assert_eq!(lowered, token_text.trim_end_matches('\n'), "{expr:?}");
    }
    assert_eq!(
        expr_source(
            &ctx,
            &Expr::new(ExprKind::Lit(Lit::Int(7, Rc::from("0x7"), false)))
        ),
        "0x7"
    );
}

#[test]
fn lower_names_match_token_printer() {
    let mut ctx = PrintCtx::empty();
    ctx.reg_names = HashMap::from([(1, "loc1".to_string())]);
    // Local register read.
    let local = Expr::new(ExprKind::Local {
        reg: 1,
        computed: None,
        ty: None,
        declared_ty: None,
    });
    assert_eq!(expr_source(&ctx, &local), "loc1");
    // Unresolved register falls back to _locN_.
    let other = Expr::new(ExprKind::Local {
        reg: 7,
        computed: None,
        ty: None,
        declared_ty: None,
    });
    assert_eq!(expr_source(&ctx, &other), "_loc7_");
    // Qualified lex display.
    let lex = Expr::new(ExprKind::GetLex {
        display: Rc::from("ns::thing"),
        raw: Rc::from("thing"),
        ty: None,
        call_type: None,
    });
    assert_eq!(expr_source(&ctx, &lex), "ns::thing");
    // Class.this display.
    let this = Expr::new(ExprKind::This {
        display: Rc::from("Sprite.this"),
        class_last: Some(Rc::from("Sprite")),
        basic_object: false,
        ty: None,
    });
    assert_eq!(expr_source(&ctx, &this), "Sprite.this");
    // Slot display.
    let slot = Expr::new(ExprKind::Slot {
        display: Rc::from("flash.display:Sprite"),
        slot_index: 0,
        slot_name_index: 0,
        scope: None,
        slot_object: None,
        ty: None,
        declared_ty: None,
    });
    assert_eq!(
        expr_source(&ctx, &slot),
        tokens_to_string(&expr_tokens(&ctx, &slot)).trim_end_matches('\n')
    );
}

#[test]
fn lower_member_forms_match_token_printer() {
    let ctx = PrintCtx::empty();
    // base.name
    let member = Expr::new(ExprKind::Member {
        base: Some(ident("obj")),
        display: Rc::from("name"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    assert_eq!(expr_source(&ctx, &member), "obj.name");
    // (1).x integer base parenthesizes.
    let int_member = Expr::new(ExprKind::Member {
        base: Some(Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false)))),
        display: Rc::from("x"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    assert_eq!(expr_source(&ctx, &int_member), "(1).x");
    // null-conditional falls back to the token rendering.
    let null_cond = Expr::new(ExprKind::Member {
        base: Some(ident("obj")),
        display: Rc::from("name"),
        dot: true,
        null_cond: true,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    assert_eq!(
        expr_source(&ctx, &null_cond),
        tokens_to_string(&expr_tokens(&ctx, &null_cond)).trim_end_matches('\n')
    );
    // Qualified suffix form base::name.
    let qualified = Expr::new(ExprKind::Member {
        base: Some(ident("ns")),
        display: Rc::from("::name"),
        dot: false,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    assert_eq!(expr_source(&ctx, &qualified), "ns::name");
}

#[test]
fn lower_body_filters_empty_and_keeps_comments() {
    let ctx = PrintCtx::empty();
    let body = Body {
        stmts: vec![
            Stmt::Expr(Expr::new(ExprKind::Lit(Lit::Int(1, Rc::from("1"), false)))),
            Stmt::Empty,
            Stmt::Comment(Rc::from(" a note")),
            Stmt::Text(Rc::from("marker()"), false),
            Stmt::Return(Some(Expr::new(ExprKind::Lit(Lit::Bool(true))))),
            Stmt::Break {
                label: Some(3),
                script_end_return: false,
                loop_id: 3,
            },
        ],
        dialect: ffdec_lib::ir::Dialect::As3,
        temp_declarations: std::collections::HashSet::new(),
    };
    let source = body_source(&ctx, &body);
    assert!(source.contains("1;"), "{source}");
    assert!(source.contains("// a note"), "{source}");
    assert!(source.contains("marker();"), "{source}");
    assert!(source.contains("return true;"), "{source}");
    assert!(source.contains("break loop3;"), "{source}");
    assert_eq!(source.matches(';').count(), 4, "{source}");
}

#[test]
fn lower_opaque_and_temp_read() {
    let ctx = ctx_with_reg(0, "this");
    let opaque = Expr::new(ExprKind::Opaque {
        name: Rc::from("SomethingItem"),
        rendered: Rc::from("rawThing"),
        prec: 0,
    });
    assert_eq!(expr_source(&ctx, &opaque), "rawThing");
    let temp = Expr::new(ExprKind::Temp {
        index: 2,
        value: None,
        dup_src: false,
        dup: false,
        set: false,
        declaration: false,
    });
    assert_eq!(expr_source(&ctx, &temp), "_temp_2");
    let _ = TypeExpr::new("*");
}
