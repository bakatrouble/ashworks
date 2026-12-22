// SPDX-License-Identifier: LGPL-3.0-or-later
//! Composed raw-text fallbacks for the remaining IR constructs
//! with no AS2 AST node (non-plain member displays, unknown
//! compound operators, empty array slots, compound `var`
//! stores, and the other shapes the token printer rendered
//! as flat text). Each builder reproduces the old token
//! printer's text for its construct over lowered children.
//! Declared-in-expression forms, parenthesized object keys,
//! combined getter/setter functions, strict-mode directives,
//! comma expressions and temp declarations lower
//! structurally and no longer reach this module.

use super::Lower;
use super::flow::ast_expr_source;
use super::{Body, ExprKind, ExprRef, Stmt};
use crate::ir::Dialect;
use crate::ir::lower::indent_lines;
use crate::ir::shape::{Prec, WrapSide};
use crate::ir::tokens::{Printer, set_value_inner};
use crate::ir::{BinOp, TypeExpr};

impl Lower<'_> {
    /// Lowered-source text of an IR expression (no trailing `;`).
    pub(super) fn src(&self, expr: &ExprRef) -> String {
        super::expr_source(self.ctx(), expr)
    }

    /// Source of a lowered child wrapped per `prec`/`side`.
    pub(super) fn wrapped_src(&self, child: &ExprRef, prec: Prec, side: WrapSide) -> String {
        ast_expr_source(&self.wrapped(child, prec, side))
    }

    /// Source of a lowered member/call base.
    pub(super) fn base_src(&self, base: &ExprRef) -> String {
        ast_expr_source(&self.base(base))
    }

    /// Source of a `try_expr` funnel application.
    pub(super) fn try_src(&self, expr: &ExprRef) -> String {
        ast_expr_source(&self.try_expr(expr, "", false))
    }

    /// Braced body text (`{\n indented lines \n}`) for a
    /// statement list, matching the token layout.
    pub(super) fn braced_body(&self, stmts: &[Stmt]) -> String {
        let body = Body {
            stmts: stmts.to_vec(),
            dialect: Dialect::As2,
            temp_declarations: std::collections::HashSet::new(),
        };
        let text = super::body_source(self.ctx(), &body);
        let indented = indent_lines(&format!("\n{text}"), 1);
        format!("{{{indented}\n}}")
    }

    /// Declared-init text (compound full form or elided value).
    pub(super) fn declared_init_text(
        &self,
        name: &str,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> Option<String> {
        match (value, compound) {
            (Some(v), Some((op, Some(compound_value))))
                if Printer::strip_coerce(v) == compound_value =>
            {
                let rhs = self.src(compound_value);
                let additive = matches!(
                    compound_value.kind,
                    ExprKind::Binary {
                        op: BinOp::Add | BinOp::Sub | BinOp::StringAdd,
                        ..
                    }
                );
                Some(if additive {
                    format!("{name} {op} ({rhs})")
                } else {
                    format!("{name} {op} {rhs}")
                })
            }
            (Some(v), _) => Some(self.src(set_value_inner(v, ty))),
            (None, _) => None,
        }
    }

    /// Declared-form text (`var name[:ty] [= init]`).
    pub(super) fn declared_text(
        &self,
        name: &str,
        ty: Option<&TypeExpr>,
        init: Option<String>,
    ) -> String {
        let ty_text = ty.map(|t| format!(":{}", self.declared_type_text(t)));
        match (ty_text, init) {
            (Some(t), Some(c)) => format!("var {name}{t} = {c}"),
            (Some(t), None) => format!("var {name}{t}"),
            (None, Some(c)) => format!("var {name} = {c}"),
            (None, None) => format!("var {name}"),
        }
    }

    /// Composed raw text for an expression construct with no
    /// AS2 AST node (see module docs). Structural kinds never
    /// reach here; the default arm renders via lowering.
    pub(super) fn gap_expr_text(&self, expr: &ExprRef) -> String {
        match &expr.kind {
            ExprKind::Member {
                base,
                display,
                dot,
                null_cond,
                ..
            } => match base {
                None => display.to_string(),
                Some(base) if *null_cond => format!("{}?.{display}", self.base_src(base)),
                Some(base) if *dot => format!("{}.{}", self.base_src(base), display),
                Some(base) => format!("{}{display}", self.base_src(base)),
            },
            ExprKind::Assign {
                target,
                value,
                compound: Some(op),
                ..
            } => format!(
                "{} {op}= {}",
                self.src(target),
                value.as_ref().map_or_else(String::new, |v| self.src(v))
            ),
            ExprKind::AssignLocal {
                reg,
                compound_op: Some(op),
                compound_value,
                ..
            } => format!(
                "{} {op}= {}",
                self.ctx().reg_name(*reg),
                compound_value
                    .as_ref()
                    .map_or_else(String::new, |v| self.src(v))
            ),
            ExprKind::ArrayLit(values) => {
                let parts: Vec<String> = values
                    .iter()
                    .map(|v| {
                        if matches!(v.kind, ExprKind::Empty) {
                            String::new()
                        } else {
                            self.src(v)
                        }
                    })
                    .collect();
                format!("[{}]", parts.join(", "))
            }
            ExprKind::CallMethod {
                receiver,
                method,
                args,
            } => format!(
                "{}.{}({})",
                self.base_src(receiver),
                method,
                args.iter()
                    .map(|a| self.src(a))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            ExprKind::New { callee, .. } => format!("new {}", self.src(callee)),
            ExprKind::As2Store { .. } => self.store_text(expr),
            ExprKind::As2Class { .. }
            | ExprKind::As2Interface { .. }
            | ExprKind::As2VarDecl { .. } => {
                let text = super::stmt_source(self.ctx(), &Stmt::Expr(expr.clone()));
                text.strip_suffix(';').unwrap_or(&text).to_string()
            }
            _ => super::expr_source(self.ctx(), expr),
        }
    }
}
