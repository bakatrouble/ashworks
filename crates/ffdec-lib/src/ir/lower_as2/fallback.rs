// SPDX-License-Identifier: LGPL-3.0-or-later
//! Composed raw-text fallbacks for IR constructs with no
//! AS2 AST node (optional chaining, `??`, `as`/`is`/`in`
//! binary forms, super/apply-type/descendants/filter,
//! declared forms in expression position, parenthesized-key
//! literals, and the other shapes the token printer rendered
//! as flat text). Each builder reproduces the old token
//! printer's text for its construct over lowered children.

use super::Lower;
use super::flow::ast_expr_source;
use super::{Body, ExprKind, ExprRef, Stmt};
use crate::ir::Dialect;
use crate::ir::shape::{self, Prec, WrapSide};
use crate::ir::temp_walk::temp_decl_header;
use crate::ir::tokens::{Printer, set_value_inner};
use crate::ir::{BinOp, TypeExpr};
use genco_lang_as3::As3;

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
        let indented = crate::ir::lower::indent_lines(&format!("\n{text}"), 1);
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
                if Printer::<As3>::strip_coerce(v) == compound_value =>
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
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive gap-construct text table kept in one match"
    )]
    pub(super) fn gap_expr_text(&self, expr: &ExprRef) -> String {
        match &expr.kind {
            ExprKind::Local {
                reg,
                declared_ty: Some(dt),
                ..
            } => {
                format!(
                    "var {}:{}",
                    self.ctx().reg_name(*reg),
                    self.declared_type_text(dt)
                )
            }
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => {
                format!("var {display}:{}", self.declared_type_text(dt))
            }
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
                declared_ty: Some(_),
                ..
            } => self.declared_assign_text(expr),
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
                declared_ty: Some(_),
                ..
            } => self.declared_local_text(expr),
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
            ExprKind::ObjectLit(pairs) => {
                let parts: Vec<String> = pairs
                    .iter()
                    .map(|pair| {
                        let name = if pair.name_paren {
                            format!("({})", self.src(&pair.name))
                        } else {
                            self.src(&pair.name)
                        };
                        let value = if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
                            format!("({})", self.src(&pair.value))
                        } else {
                            self.src(&pair.value)
                        };
                        format!("{name}: {value}")
                    })
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
            ExprKind::Binary {
                op, left, right, ..
            } => {
                let prec = shape::binop_prec(*op);
                format!(
                    "{} {} {}",
                    self.wrapped_src(left, prec, WrapSide::Left),
                    op.text(),
                    self.wrapped_src(right, prec, WrapSide::Right)
                )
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
            ExprKind::SuperMember { prefix, name } => super_text(
                prefix.as_ref().map(|p| self.src(p)),
                &format!("super.{}", self.src(name)),
            ),
            ExprKind::SuperCall { prefix, name, args } => super_text(
                prefix.as_ref().map(|p| self.src(p)),
                &format!(
                    "super.{}({})",
                    self.src(name),
                    args.iter()
                        .map(|a| self.src(a))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
            ExprKind::SuperConstruct { prefix, args } => super_text(
                prefix.as_ref().map(|p| self.src(p)),
                &format!(
                    "super({})",
                    args.iter()
                        .map(|a| self.src(a))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
            ExprKind::ApplyType { object, params } => {
                if params.is_empty() {
                    self.src(object)
                } else {
                    let parts: Vec<String> = params
                        .iter()
                        .map(|p| {
                            if matches!(p.kind, ExprKind::Lit(crate::ir::Lit::Null)) {
                                "*".to_string()
                            } else {
                                self.src(p)
                            }
                        })
                        .collect();
                    format!("{}.<{}>", self.src(object), parts.join(", "))
                }
            }
            ExprKind::Descendants { object, name } => {
                format!("{}..{}", self.base_src(object), self.src(name))
            }
            ExprKind::Filter { object, predicate } => {
                format!("{}.({})", self.src(object), self.src(predicate))
            }
            ExprKind::Temp {
                index,
                value,
                set: true,
                declaration: true,
                ..
            } => {
                let header = temp_decl_header(self.ctx().dialect, *index);
                let mut unwrapped: Option<&ExprRef> = value.as_ref();
                while let Some(v) = unwrapped {
                    match &v.kind {
                        ExprKind::Temp {
                            index: idx,
                            value: Some(inner),
                            ..
                        } if *idx == *index => unwrapped = Some(inner),
                        _ => break,
                    }
                }
                match unwrapped {
                    Some(v) => format!("{header}{}", self.try_src(v)),
                    None => header.to_string(),
                }
            }
            ExprKind::As2Store { .. } => self.store_text(expr),
            ExprKind::As2Function {
                name, params, body, ..
            } => {
                let name_text = name.as_deref().unwrap_or("");
                let params_text = params
                    .iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                let braced = self.braced_body(body);
                if name_text.is_empty() {
                    format!("function get set({params_text}) {braced}")
                } else {
                    format!("function get set {name_text}({params_text}) {braced}")
                }
            }
            ExprKind::As2Class { .. }
            | ExprKind::As2Interface { .. }
            | ExprKind::As2VarDecl { .. } => {
                let text = super::stmt_source(self.ctx(), &Stmt::Expr(expr.clone()));
                text.strip_suffix(';').unwrap_or(&text).to_string()
            }
            ExprKind::As2StrictMode { .. } => "#strict".to_string(),
            _ => super::expr_source(self.ctx(), expr),
        }
    }
}

/// `prefix.tail` when a receiver prefix exists, else `tail`.
fn super_text(prefix: Option<String>, tail: &str) -> String {
    match prefix {
        Some(prefix) => format!("{prefix}.{tail}"),
        None => tail.to_string(),
    }
}
