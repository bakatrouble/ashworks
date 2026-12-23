//! The `addHandler` function-literal declaration for FXG text
//! wrappers (stage-entered module-factory fallback).

use ash_ast::as3::ast::{
    BinOp, Expr, ExprKind, FunctionDef, FunctionSig, Param, Stmt, StmtKind, TypeRef, VarBinding,
    VarDef,
};
use ash_ids::Symbol;

use super::text::{assign_stmt, call_stmt, ident, member};

pub(crate) fn add_handler_decl() -> Stmt {
    let cond = Expr::spanless(ExprKind::Binary {
        op: BinOp::And,
        left: Box::new(Expr::spanless(ExprKind::Binary {
            op: BinOp::EqEq,
            left: Box::new(ident("moduleFactory")),
            right: Box::new(Expr::null()),
        })),
        right: Box::new(Expr::spanless(ExprKind::Is {
            value: Box::new(ident("root")),
            ty: TypeRef::simple_spanless("IFlexModuleFactory"),
        })),
    });
    let handler = FunctionDef::new(
        None,
        FunctionSig::new(
            vec![
                Param::new(Symbol::intern("event"))
                    .with_type(Some(TypeRef::simple_spanless("Event"))),
            ],
            Some(TypeRef::void_spanless()),
        ),
    )
    .with_statements(vec![
        call_stmt(
            &ident("removeEventListener"),
            &[
                member(&ident("Event"), "ADDED_TO_STAGE"),
                ident("addHandler"),
            ],
        ),
        Stmt::new(StmtKind::Comment(
            "// If we don't have a module factory by now then use the root".to_string(),
        )),
        Stmt::new(StmtKind::If {
            cond,
            then_branch: Box::new(assign_stmt(
                ident("moduleFactory"),
                Expr::call(ident("IFlexModuleFactory"), vec![ident("root")]),
            )),
            else_branch: None,
        }),
    ]);
    Stmt::new(StmtKind::Var(VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("addHandler"))
                .with_type(Some(TypeRef::simple_spanless("Function")))
                .with_init(Some(Expr::spanless(ExprKind::Function(Box::new(handler))))),
        ],
    )))
}
