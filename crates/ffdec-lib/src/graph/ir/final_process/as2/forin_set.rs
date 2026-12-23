// SPDX-License-Identifier: LGPL-3.0-or-later
//! Set-type value/object helpers for the AS2
//! for-in structuring segments (AS2
//! boundary): `SetTypeActionItem` get/set value and
//! get-object over converted forms.

use std::rc::Rc;

use crate::graph::ir::final_process::stmt_line;
use crate::graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

#[must_use]
pub(super) fn is_null_expr(expr: &ExprRef) -> bool {
    matches!(expr.kind, ExprKind::Lit(Lit::Null))
}

#[must_use]
pub(super) fn is_register_name(expr: &ExprRef, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == name)
}

#[must_use]
pub(super) fn null_expr(line: i32) -> ExprRef {
    Expr::at(ExprKind::Lit(Lit::Null), line)
}

#[must_use]
pub(super) fn comparison_sides(expr: &ExprRef) -> Option<(ExprRef, ExprRef)> {
    match &expr.kind {
        ExprKind::Binary {
            op: crate::graph::ir::BinOp::Eq | crate::graph::ir::BinOp::Neq,
            left,
            right,
            ..
        } => Some((left.clone(), right.clone())),
        _ => None,
    }
}

#[must_use]
pub(super) fn enumerate_object_at(list: &[Stmt], index: usize) -> Option<ExprRef> {
    if index == 0 {
        return None;
    }
    match &list[index - 1] {
        Stmt::Expr(e) => match &e.kind {
            ExprKind::Call {
                callee,
                args,
                receiver: None,
            } if args.len() == 1
                && matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "§§enumerate") =>
            {
                Some(args[0].clone())
            }
            _ => None,
        },
        _ => None,
    }
}

/// Store-register name of an `As2Store` expression.
#[must_use]
pub(super) fn store_register_name(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::As2Store { name, .. } => Some(name.to_string()),
        _ => None,
    }
}

/// Assigned value of a set-type expression (Java
/// `SetTypeActionItem.getValue` over store-register,
/// set-variable, set-member, set-property and
/// define-local items).
#[must_use]
pub(super) fn set_value_of_expr(expr: &ExprRef) -> Option<ExprRef> {
    match &expr.kind {
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => value.clone().or_else(|| compound_value.clone()),
        ExprKind::Assign { value, .. } | ExprKind::As2VarDecl { value, .. } => value.clone(),
        ExprKind::Call {
            callee,
            args,
            receiver: None,
        } => {
            let name = match &callee.kind {
                ExprKind::NameExpr { text, .. } => text.as_ref(),
                _ => return None,
            };
            match name {
                "set" if args.len() == 2 => Some(args[1].clone()),
                "setProperty" if args.len() == 3 => Some(args[2].clone()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Assigned value of a set-type statement.
#[must_use]
pub(super) fn set_value_of_stmt(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => set_value_of_expr(e),
        _ => None,
    }
}

/// Object (get-form) of a set-type expression (Java
/// `SetTypeActionItem.getObject`).
#[must_use]
pub(super) fn set_object_of_expr(expr: &ExprRef) -> Option<ExprRef> {
    match &expr.kind {
        ExprKind::As2Store { name, .. } => Some(Expr::at(
            ExprKind::NameExpr {
                text: name.clone(),
                name: None,
                namespace: None,
            },
            expr.line,
        )),
        ExprKind::Assign { target, .. } => match &target.kind {
            ExprKind::NameExpr { .. } => Some(Expr::at(
                ExprKind::GetVariable {
                    name: target.clone(),
                    computed: None,
                },
                expr.line,
            )),
            _ => Some(target.clone()),
        },
        ExprKind::As2VarDecl { name, .. } => Some(Expr::at(
            ExprKind::GetVariable {
                name: name.clone(),
                computed: None,
            },
            expr.line,
        )),
        ExprKind::Call {
            callee,
            args,
            receiver: None,
        } => {
            let name = match &callee.kind {
                ExprKind::NameExpr { text, .. } => text.as_ref(),
                _ => return None,
            };
            match name {
                "set" if args.len() == 2 => Some(Expr::at(
                    ExprKind::GetVariable {
                        name: args[0].clone(),
                        computed: None,
                    },
                    expr.line,
                )),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Sets the assigned value of a set-type statement
/// expression to `null` (Java `setTypeSetValue`).
pub(super) fn set_null_value_stmt(stmt: &mut Stmt) {
    let line = stmt_line(stmt);
    let null = null_expr(line);
    if let Stmt::Expr(e) = stmt {
        set_null_value_expr(Rc::make_mut(e), null);
    }
}

fn set_null_value_expr(expr: &mut Expr, null: ExprRef) {
    match &mut expr.kind {
        ExprKind::As2Store { value, .. }
        | ExprKind::Assign { value, .. }
        | ExprKind::As2VarDecl { value, .. } => {
            *value = Some(null);
        }
        ExprKind::Call { callee, args, .. } => {
            let name = match &callee.kind {
                ExprKind::NameExpr { text, .. } => text.as_ref().to_string(),
                _ => return,
            };
            match name.as_str() {
                "set" if args.len() == 2 => args[1] = null,
                "setProperty" if args.len() == 3 => args[2] = null,
                _ => {}
            }
        }
        _ => {}
    }
}

/// Statement as its defining expression (Java item
/// clone used as a value).
#[must_use]
pub(super) fn stmt_as_expr(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => Some(e.clone()),
        _ => None,
    }
}

pub(super) fn set_object_of_stmt(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => set_object_of_expr(e),
        _ => None,
    }
}
