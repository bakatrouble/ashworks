// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declaration-copy helpers for the IR inject walk
//! (split of `inject_ir_snap.rs` for the layout limit):
//! value hiding on nested declaration copies and
//! insertion into statement/expression lists.

use ffdec_graph::ir::{Expr, ExprKind, Stmt};

use super::inject_declare_ir::DeclWrapped;
use super::inject_handlers_ir::ListCtx;

/// Hides the assigned value on a declaration copy
/// (Java `declaration.show_value = false`).
pub(super) fn hide_value(wrapped: DeclWrapped) -> DeclWrapped {
    match wrapped {
        DeclWrapped::Stmt(Stmt::AssignLocal {
            reg,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
            ..
        }) => DeclWrapped::Stmt(Stmt::AssignLocal {
            reg,
            value: None,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
        }),
        DeclWrapped::Stmt(Stmt::Assign {
            target,
            compound,
            ty,
            declared,
            ..
        }) => DeclWrapped::Stmt(Stmt::Assign {
            target,
            value: None,
            compound,
            ty,
            declared,
        }),
        DeclWrapped::Expr(e) => {
            let kind = match &e.kind {
                ExprKind::AssignLocal {
                    reg,
                    compound_op,
                    compound_value,
                    ty,
                    hide_value,
                    declared_ty,
                    ..
                } => ExprKind::AssignLocal {
                    reg: *reg,
                    value: None,
                    compound_op: compound_op.clone(),
                    compound_value: compound_value.clone(),
                    ty: ty.clone(),
                    hide_value: *hide_value,
                    declared_ty: declared_ty.clone(),
                },
                ExprKind::Assign {
                    target,
                    compound,
                    ty,
                    declared_ty,
                    init_property,
                    ..
                } => ExprKind::Assign {
                    target: target.clone(),
                    value: None,
                    compound: compound.clone(),
                    ty: ty.clone(),
                    declared_ty: declared_ty.clone(),
                    init_property: *init_property,
                },
                _ => return DeclWrapped::Expr(e),
            };
            DeclWrapped::Expr(Expr::at(kind, e.line))
        }
        other @ DeclWrapped::Stmt(_) => other,
    }
}

pub(super) fn insert_wrapped_before(ctx: &mut ListCtx<'_>, index: usize, wrapped: DeclWrapped) {
    match (ctx, wrapped) {
        (ListCtx::Stmts(items), DeclWrapped::Stmt(s)) => items.insert(index, s),
        (ListCtx::Stmts(items), DeclWrapped::Expr(e)) => items.insert(index, Stmt::Expr(e)),
        (ListCtx::Exprs(items), DeclWrapped::Expr(e)) => items.insert(index, e),
        (ListCtx::Exprs(_), DeclWrapped::Stmt(_)) => {}
    }
}
