// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> asc AST lowering: call-family forms.

use std::rc::Rc;

use ffdec_graph::ir::lower::expr_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{BinOp, Expr, ExprKind, Lit};

fn ident(name: &str) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(name),
        name: None,
        namespace: None,
    })
}

fn bin(
    op: BinOp,
    left: ffdec_graph::ir::ExprRef,
    right: ffdec_graph::ir::ExprRef,
) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::Binary {
        op,
        left,
        right,
        coerce_left: None,
        coerce_right: None,
    })
}

fn int_lit(v: i32) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::Lit(Lit::Int(v, Rc::from(v.to_string()), false)))
}

#[test]
fn lower_call_family() {
    let ctx = PrintCtx::empty();
    // Plain call and method call.
    let expr = Expr::new(ExprKind::Call {
        callee: ident("f"),
        args: vec![int_lit(1)],
        receiver: None,
    });
    assert_eq!(expr_source(&ctx, &expr), "f(1)");
    let expr = Expr::new(ExprKind::CallMethod {
        receiver: ident("obj"),
        method: Rc::from("run"),
        args: vec![],
    });
    assert_eq!(expr_source(&ctx, &expr), "obj.run()");
    // Non-primary callee parenthesizes.
    let callee = bin(BinOp::Add, ident("a"), ident("b"));
    let expr = Expr::new(ExprKind::Call {
        callee,
        args: vec![],
        receiver: None,
    });
    assert_eq!(expr_source(&ctx, &expr), "(a + b)()");
    // New with a plain callee.
    let expr = Expr::new(ExprKind::New {
        callee: ident("Foo"),
        args: vec![int_lit(3)],
    });
    assert_eq!(expr_source(&ctx, &expr), "new Foo(3)");
    // GetDefinitionByName with a namespace prefix.
    let expr = Expr::new(ExprKind::GetDefByName {
        qualified: false,
        ns_prefix: Some(Rc::from("flash.display")),
        name: Expr::new(ExprKind::Lit(Lit::Str(Rc::from("Sprite")))),
    });
    assert_eq!(
        expr_source(&ctx, &expr),
        "(getDefinitionByName(\"flash.display\" + \".\" + \"Sprite\"))"
    );
    // Super call and super construct.
    let expr = Expr::new(ExprKind::SuperCall {
        prefix: None,
        name: ident("init"),
        args: vec![],
    });
    assert_eq!(expr_source(&ctx, &expr), "super.init()");
    let expr = Expr::new(ExprKind::SuperConstruct {
        prefix: None,
        args: vec![int_lit(1)],
    });
    assert_eq!(expr_source(&ctx, &expr), "super(1)");
    // Pseudo-calls.
    let expr = Expr::new(ExprKind::FindProperty { name: ident("x") });
    assert_eq!(expr_source(&ctx, &expr), "§§findproperty(x)");
    let expr = Expr::new(ExprKind::Swap);
    assert_eq!(expr_source(&ctx, &expr), "§§swap()");
    let expr = Expr::new(ExprKind::Pop(None, 0));
    assert_eq!(expr_source(&ctx, &expr), "§§pop()");
    let expr = Expr::new(ExprKind::HasNext {
        obj: Some(ident("o")),
        index: None,
    });
    assert_eq!(expr_source(&ctx, &expr), "§§hasnext(o, null)");
    // Apply-type and descendants and filter.
    let expr = Expr::new(ExprKind::ApplyType {
        object: ident("Vector"),
        params: vec![ident("int")],
    });
    assert_eq!(expr_source(&ctx, &expr), "Vector.<int>");
    let expr = Expr::new(ExprKind::Descendants {
        object: ident("xml"),
        name: ident("item"),
    });
    assert_eq!(expr_source(&ctx, &expr), "xml..item");
    let expr = Expr::new(ExprKind::Filter {
        object: ident("xml"),
        predicate: bin(BinOp::Gt, ident("@n"), int_lit(0)),
    });
    assert_eq!(expr_source(&ctx, &expr), "xml.(@n > 0)");
}
