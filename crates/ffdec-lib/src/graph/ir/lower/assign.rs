// SPDX-License-Identifier: LGPL-3.0-or-later
//! Assignment and object-literal lowering: plain and declared
//! (`var`) set forms, replicating the token printer's
//! full-form compound declarations and set-coerce elision.

use ash_ast::as3::ast::{self as ast, AssignOp};
use ash_ids::Symbol;

use super::Lower;
use crate::graph::ir::coerce::{resolve_set_coerce_value, strip_coerce};
use crate::graph::ir::{BinOp, ExprKind, ExprRef, TypeExpr};

/// Compound assignment operator text to asc form.
fn assign_op(text: &str) -> Option<AssignOp> {
    Some(match text {
        "+" => AssignOp::Plus,
        "-" => AssignOp::Minus,
        "*" => AssignOp::Star,
        "/" => AssignOp::Slash,
        "%" => AssignOp::Percent,
        "&" => AssignOp::Amp,
        "|" => AssignOp::Pipe,
        "^" => AssignOp::Caret,
        "<<" => AssignOp::Shl,
        ">>" => AssignOp::Shr,
        ">>>" => AssignOp::ShrU,
        _ => return None,
    })
}

/// Binary operator text (full-form declarations) to asc form.
fn binop_of(text: &str) -> Option<ast::BinOp> {
    Some(match text {
        "+" => ast::BinOp::Add,
        "-" => ast::BinOp::Sub,
        "*" => ast::BinOp::Mul,
        "/" => ast::BinOp::Div,
        "%" => ast::BinOp::Mod,
        "<<" => ast::BinOp::Shl,
        ">>" => ast::BinOp::Shr,
        ">>>" => ast::BinOp::ShrU,
        "&" => ast::BinOp::BitAnd,
        "|" => ast::BinOp::BitOr,
        "^" => ast::BinOp::BitXor,
        "==" => ast::BinOp::EqEq,
        "===" => ast::BinOp::EqEqEq,
        "!=" => ast::BinOp::BangEq,
        "!==" => ast::BinOp::BangEqEq,
        "<" => ast::BinOp::Lt,
        "<=" => ast::BinOp::LtEq,
        ">" => ast::BinOp::Gt,
        ">=" => ast::BinOp::GtEq,
        "&&" => ast::BinOp::And,
        "||" => ast::BinOp::Or,
        "in" => ast::BinOp::In,
        _ => return None,
    })
}

impl Lower<'_> {
    /// Assignment expression tail value: compound text maps to
    /// an `AssignOp`; plain values pass set-coerce elision.
    fn assign_value(
        &self,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> Option<(AssignOp, ast::Expr)> {
        if let Some(op) = compound {
            let op = assign_op(op)?;
            let value = value.map_or_else(
                || ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
                |v| self.expr(v),
            );
            Some((op, value))
        } else {
            let value = value.map_or_else(
                || ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
                |v| self.expr(resolve_set_coerce_value(v, ty)),
            );
            Some((AssignOp::Eq, value))
        }
    }

    /// Plain (non-declared) assignment expression lowering
    /// (`None` when the compound operator has no asc form).
    pub(super) fn assign(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> Option<ast::Expr> {
        self.assign_value(value, compound, ty).map(|(op, value)| {
            ast::Expr::spanless(ast::ExprKind::Assign {
                op,
                target: Box::new(self.expr(target)),
                value: Box::new(value),
            })
        })
    }

    /// Set-local expression lowering (non-declared forms;
    /// `None` when the compound operator has no asc form).
    pub(super) fn assign_local(
        &self,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
        hide_value: bool,
    ) -> Option<ast::Expr> {
        let name = Symbol::intern(&self.ctx().reg_name(reg));
        if hide_value {
            return Some(ast::Expr::spanless(ast::ExprKind::Ident(name)));
        }
        let target = ast::Expr::spanless(ast::ExprKind::Ident(name));
        let (op_text, value) = match compound {
            Some((op, cv)) => (Some(op), cv),
            None => (None, value),
        };
        self.assign_value(value, op_text, ty).map(|(op, value)| {
            ast::Expr::spanless(ast::ExprKind::Assign {
                op,
                target: Box::new(target),
                value: Box::new(value),
            })
        })
    }

    /// Declared-form initializer shared by set-local and
    /// set-property declarations: the compound full form
    /// (`name op value`) when the stored value is the compound
    /// result, else the set-coerce-elided value.
    pub(super) fn declared_init(
        &self,
        name: Symbol,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> Option<ast::Expr> {
        match (value, compound) {
            (Some(v), Some((op, Some(compound_value)))) if strip_coerce(v) == compound_value => {
                let rhs = self.expr(compound_value);
                let additive = matches!(
                    compound_value.kind,
                    ExprKind::Binary {
                        op: BinOp::Add | BinOp::Sub | BinOp::StringAdd,
                        ..
                    }
                );
                Some(ast::Expr::spanless(ast::ExprKind::Binary {
                    op: binop_of(op)?,
                    left: Box::new(ast::Expr::spanless(ast::ExprKind::Ident(name))),
                    right: Box::new(if additive { Self::paren(rhs) } else { rhs }),
                }))
            }
            (Some(v), _) => Some(self.expr(resolve_set_coerce_value(v, ty))),
            (None, _) => None,
        }
    }
}
