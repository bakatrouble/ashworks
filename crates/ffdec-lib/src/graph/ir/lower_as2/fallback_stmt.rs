// SPDX-License-Identifier: LGPL-3.0-or-later
//! Composed raw-text fallbacks for statements with no AS2
//! AST node (see `fallback` module docs).

use ash_ast::as2::ast::{
    Expr as As2Expr, ForCondition, Statement as As2Statement, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::assign::declare_stmt;
use crate::graph::ir::shape::{self, Prec, WrapSide};
use crate::graph::ir::{BinOp, ExprKind, Stmt};

impl Lower<'_> {
    /// Structural lowering for statement constructs whose
    /// plain forms have no AS2 AST node (see module docs).
    /// Structural kinds never reach here; the default arm
    /// renders via lowering into placeholder text.
    pub(super) fn gap_stmt(&self, stmt: &Stmt) -> As2Statement {
        match stmt {
            Stmt::AssignLocal { .. } => self.assign_local_fallback(stmt),
            Stmt::Assign { declared: true, .. } => {
                let Stmt::Assign {
                    target,
                    value,
                    compound,
                    ty,
                    ..
                } = stmt
                else {
                    return As2Statement::placeholder(String::new());
                };
                let name = match &target.kind {
                    ExprKind::Member {
                        eval_name: Some(n), ..
                    } => n.to_string(),
                    ExprKind::Slot { display, .. }
                    | ExprKind::GetLex { display, .. }
                    | ExprKind::Member { display, .. }
                    | ExprKind::NameExpr { text: display, .. } => display.to_string(),
                    ExprKind::Local { reg, .. } => self.ctx().reg_name(*reg),
                    _ => self.src(target),
                };
                let init = match self.declared_init(
                    &name,
                    value.as_ref(),
                    compound.as_deref().map(|op| (op, value.as_ref())),
                    ty.as_ref(),
                ) {
                    Some(init) => Some(init),
                    None if value.is_some() => Some(As2Expr::placeholder(format!(
                        "{} {} {}",
                        name,
                        compound.as_deref().unwrap_or(""),
                        value.as_ref().map_or_else(String::new, |v| self.src(v))
                    ))),
                    None => None,
                };
                declare_stmt(name, ty.as_ref().map(|t| self.declared_type_name(t)), init)
            }
            Stmt::TempDecl { header, value, .. } => {
                let Some(rest) = header.strip_prefix("var ") else {
                    return As2Statement::placeholder(format!("{header}{}", self.try_src(value)));
                };
                let rest = rest.strip_suffix(" = ").unwrap_or(rest);
                let (name_text, ty_text) = match rest.split_once(':') {
                    Some((name, ty)) => (name, Some(ty.to_string())),
                    None => (rest, None),
                };
                if name_text.is_empty() {
                    return As2Statement::placeholder(format!("{header}{}", self.try_src(value)));
                }
                let init = if matches!(value.kind, ExprKind::Empty) {
                    None
                } else {
                    Some(self.try_expr(value, "", false))
                };
                declare_stmt(name_text.to_string(), ty_text, init)
            }
            Stmt::Push { value, .. } => value.as_ref().map_or_else(
                || As2Statement::placeholder(String::new()),
                |v| Spanned::expr_stmt(self.try_expr(v, "", false)),
            ),
            Stmt::Return(Some(value)) => Spanned::new(
                Span::default(),
                As2StatementKind::Return(vec![self.expr(value)]),
            ),
            _ => self.gap_for_in_stmt(stmt),
        }
    }

    /// Declared set-local fallback (`var name[:ty] = value`).
    fn assign_local_fallback(&self, stmt: &Stmt) -> As2Statement {
        let Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            ..
        } = stmt
        else {
            return As2Statement::placeholder(String::new());
        };
        let name = self.ctx().reg_name(*reg);
        let init = match self.declared_init(
            &name,
            value.as_ref(),
            compound_op
                .as_deref()
                .map(|op| (op, compound_value.as_ref())),
            ty.as_ref(),
        ) {
            Some(init) => Some(init),
            None if value.is_some() => Some(As2Expr::placeholder(format!(
                "{} {} {}",
                name,
                compound_op.as_deref().unwrap_or(""),
                compound_value
                    .as_ref()
                    .map_or_else(String::new, |v| self.src(v))
            ))),
            None => None,
        };
        declare_stmt(name, ty.as_ref().map(|t| self.declared_type_name(t)), init)
    }

    /// AS2 `for..in` fallback (`for (var in obj) body`).
    fn as2_for_in_fallback(&self, stmt: &Stmt) -> As2Statement {
        let Stmt::As2ForIn {
            define,
            variable,
            obj,
            body,
            label,
        } = stmt
        else {
            return As2Statement::placeholder(String::new());
        };
        let var_text = variable.as_ref().map_or_else(String::new, |v| self.src(v));
        let collection = if shape::precedence(obj) > Prec::Primary {
            Self::paren(self.expr(obj))
        } else {
            self.expr(obj)
        };
        Self::labeled(
            *label,
            Spanned::new(
                Span::default(),
                As2StatementKind::ForIn {
                    condition: ForCondition::Enumerate {
                        variable: var_text,
                        declare: *define,
                        object: collection,
                    },
                    body: Box::new(Spanned::block(self.stmts(body))),
                },
            ),
        )
    }

    /// Second dispatch group of [`Self::gap_stmt`].
    fn gap_for_in_stmt(&self, stmt: &Stmt) -> As2Statement {
        match stmt {
            Stmt::ForIn {
                each,
                expr,
                body,
                label,
                ..
            } => {
                let ExprKind::Binary {
                    op: BinOp::In,
                    left,
                    right,
                    ..
                } = &expr.kind
                else {
                    return Self::labeled(
                        *label,
                        As2Statement::placeholder(format!(
                            "for ({}) {}",
                            self.src(expr),
                            self.braced_block_string(body)
                        )),
                    );
                };
                if *each {
                    // No `each` form in the AS2 AST.
                    let prec = shape::binop_prec(BinOp::In);
                    return Self::labeled(
                        *label,
                        As2Statement::placeholder(format!(
                            "for each ({} in {}) {}",
                            self.wrapped_src(left, prec, WrapSide::Left),
                            self.wrapped_src(right, prec, WrapSide::Right),
                            self.braced_block_string(body)
                        )),
                    );
                }
                let prec = shape::binop_prec(BinOp::In);
                Self::labeled(
                    *label,
                    Spanned::new(
                        Span::default(),
                        As2StatementKind::ForIn {
                            condition: ForCondition::Enumerate {
                                variable: self.wrapped_src(left, prec, WrapSide::Left),
                                declare: false,
                                object: self.wrapped(right, prec, WrapSide::Right),
                            },
                            body: Box::new(Spanned::block(self.stmts(body))),
                        },
                    ),
                )
            }
            Stmt::As2ForIn { .. } => self.as2_for_in_fallback(stmt),
            Stmt::Try {
                body,
                catches,
                finally,
            } => self.try_stmt(stmt, body, catches, finally.as_deref()),
            Stmt::Expr(expr) if matches!(expr.kind, ExprKind::As2Store { define: true, .. }) => {
                let ExprKind::As2Store {
                    name,
                    hide_value,
                    value,
                    compound,
                    compound_value,
                    ..
                } = &expr.kind
                else {
                    return As2Statement::placeholder(String::new());
                };
                Spanned::expr_stmt(super::declare::store_kind(
                    &super::declare::StoreKindInputs {
                        lower: self,
                        name,
                        define: true,
                        temporary: false,
                        hide_value: *hide_value,
                        value: value.as_ref(),
                        compound: compound.as_deref(),
                        compound_value: compound_value.as_ref(),
                    },
                ))
            }
            _ => As2Statement::placeholder(super::stmt_source(self.ctx(), stmt)),
        }
    }
}
