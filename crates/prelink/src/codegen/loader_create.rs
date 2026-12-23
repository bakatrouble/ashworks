//! Shared `callInContext` / `create()` bodies for the loader
//! shapes (`PreLink.java:1880-1905`).

use ash_ast::as3::ast::{BinOp, Expr, ExprKind, Param, Stmt, StmtKind, TypeRef};
use ash_ids::Symbol;

use super::emit::{
    assign, bin_op, call_stmt, ident, if_block, if_stmt, index_expr, member, new_call, not_expr,
    quoted, ret, var_stmt,
};
use super::loader::LoaderData;

/// Shared `callInContext` parameters (`PreLink.java:1880-1888`).
pub(super) fn call_in_context_params() -> Vec<Param> {
    vec![
        Param::new(Symbol::intern("fn")).with_type(Some(TypeRef::simple_spanless("Function"))),
        Param::new(Symbol::intern("thisArg")).with_type(Some(TypeRef::simple_spanless("Object"))),
        Param::new(Symbol::intern("argArray")).with_type(Some(TypeRef::simple_spanless("Array"))),
        Param::new(Symbol::intern("returns"))
            .with_type(Some(TypeRef::simple_spanless("Boolean")))
            .with_default(Some(Expr::boolean(true))),
    ]
}

/// Shared `callInContext` body (`PreLink.java:1880-1888`).
pub(super) fn call_in_context_stmts() -> Vec<Stmt> {
    let apply = || {
        call_stmt(
            member(ident("fn"), "apply"),
            vec![ident("thisArg"), ident("argArray")],
        )
    };
    vec![Stmt::new(StmtKind::If {
        cond: ident("returns"),
        then_branch: Box::new(ret(Some(Expr::call(
            member(ident("fn"), "apply"),
            vec![ident("thisArg"), ident("argArray")],
        )))),
        else_branch: Some(Box::new(apply())),
    })]
}

/// Shared `create()` body (`PreLink.java:1891-1905`): the
/// `mainClassName` declaration differs between the application and
/// library shapes and is supplied by the caller.
pub(super) fn loader_create_stmts(
    data: &LoaderData,
    main_class_name_decl: Stmt,
    include_apply_guard: bool,
) -> Vec<Stmt> {
    let mut body: Vec<Stmt> = Vec::new();
    if include_apply_guard {
        body.push(if_stmt(
            bin_op(
                BinOp::And,
                bin_op(
                    BinOp::Gt,
                    member(ident("params"), "length"),
                    Expr::number("0"),
                ),
                not_expr(Expr::paren(Expr::spanless(ExprKind::Is {
                    value: Box::new(index_expr(ident("params"), Expr::number("0"))),
                    ty: TypeRef::simple_spanless("String"),
                }))),
            ),
            ret(Some(Expr::call(
                member(member(Expr::spanless(ExprKind::Super), "create"), "apply"),
                vec![Expr::spanless(ExprKind::This), ident("params")],
            ))),
        ));
    }
    body.push(main_class_name_decl);
    body.extend([
        var_stmt(
            "mainClass",
            Some("Class"),
            Some(Expr::spanless(ExprKind::As {
                value: Box::new(Expr::call(
                    ident("getDefinitionByName"),
                    vec![ident("mainClassName")],
                )),
                ty: TypeRef::simple_spanless("Class"),
            })),
            &[],
            Vec::new(),
        ),
        if_stmt(not_expr(ident("mainClass")), ret(Some(Expr::null()))),
        var_stmt(
            "instance",
            Some("Object"),
            Some(new_call(ident("mainClass"), Vec::new())),
            &[],
            Vec::new(),
        ),
        if_stmt(
            Expr::spanless(ExprKind::Is {
                value: Box::new(ident("instance")),
                ty: TypeRef::simple_spanless("IFlexModule"),
            }),
            assign(
                member(
                    Expr::paren(Expr::spanless(ExprKind::As {
                        value: Box::new(ident("instance")),
                        ty: TypeRef::simple_spanless("IFlexModule"),
                    })),
                    "moduleFactory",
                ),
                Expr::spanless(ExprKind::This),
            ),
        ),
    ]);
    if !data.fonts.is_empty() {
        // `codegenRegisterEmbeddedFonts` (PreLink.java:1970-1986).
        body.push(if_block(
            bin_op(
                BinOp::EqEq,
                member(ident("params"), "length"),
                Expr::number("0"),
            ),
            vec![
                call_stmt(
                    member(ident("Singleton"), "registerClass"),
                    vec![
                        quoted("mx.core::IEmbeddedFontRegistry"),
                        Expr::spanless(ExprKind::As {
                            value: Box::new(Expr::call(
                                ident("getDefinitionByName"),
                                vec![quoted("mx.core::EmbeddedFontRegistry")],
                            )),
                            ty: TypeRef::simple_spanless("Class"),
                        }),
                    ],
                ),
                call_stmt(
                    member(ident("EmbeddedFontRegistry"), "registerFonts"),
                    vec![
                        index_expr(Expr::call(ident("info"), Vec::new()), quoted("fonts")),
                        Expr::spanless(ExprKind::This),
                    ],
                ),
            ],
        ));
    }
    body.push(ret(Some(ident("instance"))));
    body
}
