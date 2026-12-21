// SPDX-License-Identifier: LGPL-3.0-or-later
//! Composed raw-text fallbacks for statements with no AS2
//! AST node (see `fallback` module docs).

use std::fmt::Write as _;

use super::Lower;
use crate::ir::shape::{self, Prec, WrapSide};
use crate::ir::{BinOp, ExprKind, ExprRef, Stmt};

impl Lower<'_> {
    /// Declared set-local text for an `AssignLocal` expression.
    pub(super) fn declared_local_text(&self, expr: &ExprRef) -> String {
        let ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            declared_ty,
            ..
        } = &expr.kind
        else {
            return String::new();
        };
        let name = self.ctx().reg_name(*reg);
        let effective_ty = declared_ty.as_ref().or(ty.as_ref());
        let init = self.declared_init_text(
            &name,
            value.as_ref(),
            compound_op
                .as_deref()
                .map(|op| (op, compound_value.as_ref())),
            effective_ty,
        );
        self.declared_text(&name, effective_ty, init)
    }

    /// Declared set-property text for an `Assign` expression.
    pub(super) fn declared_assign_text(&self, expr: &ExprRef) -> String {
        let ExprKind::Assign {
            target,
            value,
            compound,
            declared_ty,
            ..
        } = &expr.kind
        else {
            return String::new();
        };
        let name = match &target.kind {
            ExprKind::Member {
                eval_name: Some(name),
                ..
            } => name.to_string(),
            ExprKind::Slot { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Member { display, .. }
            | ExprKind::NameExpr { text: display, .. } => display.to_string(),
            ExprKind::Local { reg, .. } => self.ctx().reg_name(*reg),
            _ => self.src(target),
        };
        let init = self.declared_init_text(
            &name,
            value.as_ref(),
            compound.as_deref().map(|op| (op, value.as_ref())),
            declared_ty.as_ref(),
        );
        self.declared_text(&name, declared_ty.as_ref(), init)
    }

    /// AS2 store text (token printer `store` shape).
    pub(super) fn store_text(&self, expr: &ExprRef) -> String {
        let ExprKind::As2Store {
            name,
            define,
            hide_value,
            value,
            compound,
            compound_value,
            ..
        } = &expr.kind
        else {
            return String::new();
        };
        if *define {
            return match (compound, value) {
                (Some(op), _) => format!(
                    "var {name} {op}= {}",
                    compound_value
                        .as_ref()
                        .map_or_else(String::new, |v| self.src(v))
                ),
                (None, Some(value)) if !hide_value => {
                    format!("var {name} = {}", self.src(value))
                }
                (None, _) => format!("var {name}"),
            };
        }
        match (compound, value) {
            (Some(op), _) => format!(
                "{name} {op}= {}",
                compound_value
                    .as_ref()
                    .map_or_else(String::new, |v| self.src(v))
            ),
            (None, Some(value)) if !hide_value => {
                format!("{name} = {}", self.src(value))
            }
            (None, _) => name.to_string(),
        }
    }

    /// Composed raw text for a statement construct with no
    /// AS2 AST node (see module docs). Structural kinds never
    /// reach here; the default arm renders via lowering.
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive gap-construct text table kept in one match"
    )]
    pub(super) fn gap_stmt_text(&self, stmt: &Stmt) -> String {
        match stmt {
            Stmt::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                ..
            } => {
                let name = self.ctx().reg_name(*reg);
                let init = self.declared_init_text(
                    &name,
                    value.as_ref(),
                    compound_op
                        .as_deref()
                        .map(|op| (op, compound_value.as_ref())),
                    ty.as_ref(),
                );
                self.declared_text(&name, ty.as_ref(), init)
            }
            Stmt::Assign { declared: true, .. } => {
                let Stmt::Assign {
                    target,
                    value,
                    compound,
                    ty,
                    ..
                } = stmt
                else {
                    return String::new();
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
                let init = self.declared_init_text(
                    &name,
                    value.as_ref(),
                    compound.as_deref().map(|op| (op, value.as_ref())),
                    ty.as_ref(),
                );
                self.declared_text(&name, ty.as_ref(), init)
            }
            Stmt::TempDecl { header, value, .. } => {
                if matches!(value.kind, ExprKind::Empty) {
                    header.strip_suffix(" = ").unwrap_or(header).to_string()
                } else {
                    format!("{header}{}", self.try_src(value))
                }
            }
            Stmt::Push { value, .. } => {
                value.as_ref().map_or_else(String::new, |v| self.try_src(v))
            }
            Stmt::Return(Some(value)) => format!("return {}", self.src(value)),
            Stmt::ForIn {
                each, expr, body, ..
            } => {
                let braced = self.braced_body(body);
                match &expr.kind {
                    ExprKind::Binary {
                        op: BinOp::In,
                        left,
                        right,
                        ..
                    } => {
                        let prec = shape::binop_prec(BinOp::In);
                        format!(
                            "for {}({} in {}) {braced}",
                            if *each { "each " } else { "" },
                            self.wrapped_src(left, prec, WrapSide::Left),
                            self.wrapped_src(right, prec, WrapSide::Right)
                        )
                    }
                    _ => format!("for ({}) {braced}", self.src(expr)),
                }
            }
            Stmt::As2ForIn {
                define,
                variable,
                obj,
                body,
                ..
            } => {
                let var_text = variable.as_ref().map_or_else(String::new, |v| self.src(v));
                let binding = if *define {
                    format!("var {var_text}")
                } else {
                    var_text
                };
                let collection = if shape::precedence(obj) > Prec::Primary {
                    format!("({})", self.src(obj))
                } else {
                    self.src(obj)
                };
                format!("for ({binding} in {collection}) {}", self.braced_body(body))
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                let finally_stmts = finally.as_deref().unwrap_or(&[]);
                let mut text = format!("try {}", self.braced_body(body));
                for catch in catches {
                    let ty = if catch.ty.is_empty() {
                        String::new()
                    } else {
                        format!(":{}", catch.ty)
                    };
                    let _ = write!(
                        text,
                        " catch ({}{ty}) {}",
                        catch.var,
                        self.braced_body(&catch.body)
                    );
                }
                if catches.is_empty() || !finally_stmts.is_empty() {
                    let _ = write!(text, " finally {}", self.braced_body(finally_stmts));
                }
                text
            }
            Stmt::Expr(expr) if matches!(expr.kind, ExprKind::As2Store { define: true, .. }) => {
                self.store_text(expr)
            }
            _ => super::stmt_source(self.ctx(), stmt),
        }
    }
}
