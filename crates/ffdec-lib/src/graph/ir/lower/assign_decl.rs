// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declared-form assignment lowering (split from
//! `assign` for the layout limit): declared set-local /
//! set-property statements, object literals, temp
//! declarations.

use ash_ast::as3::ast::{self as ast, ObjectKey};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::graph::ecma::number_to_string;
use crate::graph::ir::temp_walk::temp_decl_header;
use crate::graph::ir::{ExprKind, ExprRef, Lit, ObjectPair, Stmt, TypeExpr};

impl Lower<'_> {
    /// Declared-form expression fallback (`var name[:ty] …`
    /// has no expression form; compound full-form init text
    /// when the operator has no asc binary spelling).
    pub(super) fn declared_expr_fallback(
        &self,
        name_text: &str,
        ty: Option<&TypeExpr>,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
    ) -> ast::Expr {
        let name = Symbol::intern(name_text);
        let init_text = match self.declared_init(name, value, compound, ty) {
            Some(init) => format!(" = {}", Self::render_expr(&init)),
            None if value.is_some() => {
                let (op, cv) = compound.unwrap_or(("", None));
                let rhs = cv.map_or_else(String::new, |v| Self::render_expr(&self.expr(v)));
                format!(" = {name_text} {op} {rhs}")
            }
            None => String::new(),
        };
        let ty_suffix = ty.map_or_else(String::new, |t| self.declared_ty_suffix(t));
        Self::placeholder(&format!("var {name_text}{ty_suffix}{init_text}"))
    }

    /// Declared set-local statement (`var name[:ty] = value`).
    pub(super) fn declared_local_stmt(
        &self,
        _whole: &Stmt,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> ast::Stmt {
        let name = Symbol::intern(&self.ctx().reg_name(reg));
        let init = match self.declared_init(name, value, compound, ty) {
            Some(init) => Some(init),
            // Full-form compound whose operator has no asc
            // binary spelling; every other `None` is the
            // token printer's var-only form (`var name`).
            None if value.is_some() => Some(Self::placeholder(&format!(
                "{} {} {}",
                self.ctx().reg_name(reg),
                compound.map_or("", |(op, _)| op),
                compound
                    .and_then(|(_, cv)| cv)
                    .map_or_else(String::new, |v| { Self::render_expr(&self.expr(v)) })
            ))),
            None => None,
        };
        self.var_stmt(name, ty, init)
    }

    /// Declared set-property statement (`var name[:ty] = value`
    /// over the slot/member display name).
    pub(super) fn declared_assign_stmt(
        &self,
        _whole: &Stmt,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> ast::Stmt {
        let name_text = match &target.kind {
            ExprKind::Member {
                eval_name: Some(name),
                ..
            } => name.to_string(),
            ExprKind::Slot { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Member { display, .. }
            | ExprKind::NameExpr { text: display, .. } => display.to_string(),
            ExprKind::Local { reg, .. } => self.ctx().reg_name(*reg),
            _ => Self::render_expr(&self.expr(target)),
        };
        let name = Symbol::intern(&name_text);
        let init = match self.declared_init(name, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => Some(Self::placeholder(&format!(
                "{} {} {}",
                name_text,
                compound.map_or("", |(op, _)| op),
                compound
                    .and_then(|(_, cv)| cv)
                    .map_or_else(String::new, |v| { Self::render_expr(&self.expr(v)) })
            ))),
            None => None,
        };
        self.var_stmt(name, ty, init)
    }

    /// One-binding `var` statement for declared forms.
    pub(super) fn var_stmt(
        &self,
        name: Symbol,
        ty: Option<&TypeExpr>,
        init: Option<ast::Expr>,
    ) -> ast::Stmt {
        let binding = ast::VarBinding::new(name)
            .with_type(ty.map(|t| self.declared_type_ref(t)))
            .with_init(init);
        ast::Stmt::new(ast::StmtKind::Var(ast::VarDef::new(false, vec![binding])))
    }

    /// Object literal lowering (computed keys keep their
    /// parenthesized/bare spellings as `ObjectKey::Computed`).
    pub(super) fn object(&self, _whole: &ExprRef, pairs: &[ObjectPair]) -> ast::Expr {
        let mut fields: Vec<(ObjectKey, ast::Expr)> = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let key = if pair.name_paren {
                ObjectKey::Computed {
                    expr: Box::new(self.expr(&pair.name)),
                    parenthesized: true,
                }
            } else {
                match &pair.name.kind {
                    ExprKind::Lit(Lit::Str(text)) => ObjectKey::Str(text.to_string()),
                    ExprKind::Lit(Lit::Int(_, display, _)) => ObjectKey::Num(display.to_string()),
                    ExprKind::Lit(Lit::Number(value)) => ObjectKey::Num(number_to_string(*value)),
                    ExprKind::NameExpr { text, .. } if names::is_plain_segment(text) => {
                        ObjectKey::Ident(Symbol::intern(text))
                    }
                    _ => match self.expr(&pair.name).kind {
                        ast::ExprKind::Ident(name) => ObjectKey::Ident(name),
                        other => ObjectKey::Computed {
                            expr: Box::new(ast::Expr::spanless(other)),
                            parenthesized: false,
                        },
                    },
                }
            };
            let value = self.expr(&pair.value);
            let value = if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
                Self::paren(value)
            } else {
                value
            };
            fields.push((key, value));
        }
        ast::Expr::spanless(ast::ExprKind::Object(fields))
    }

    /// Expression statement, lifting declared forms (which the
    /// token printer renders as `var …`) to `Var` statements.
    pub(super) fn expr_stmt(&self, stmt: &Stmt, expr: &ExprRef) -> ast::Stmt {
        match &expr.kind {
            ExprKind::Local {
                reg,
                declared_ty: Some(dt),
                ..
            } => {
                let name = Symbol::intern(&self.ctx().reg_name(*reg));
                self.var_stmt(name, Some(dt), None)
            }
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => self.var_stmt(Symbol::intern(display), Some(dt), None),
            ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                declared_ty: Some(dt),
                ..
            } => self.declared_local_stmt(
                stmt,
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                Some(dt).or(ty.as_ref()),
            ),
            ExprKind::Assign {
                target,
                value,
                compound,
                declared_ty: Some(dt),
                ..
            } => self.declared_assign_stmt(
                stmt,
                target,
                value.as_ref(),
                compound.as_deref().map(|op| (op, value.as_ref())),
                Some(dt),
            ),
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
                self.temp_decl_stmt(stmt, &header, unwrapped)
            }
            _ => ast::Stmt::new(ast::StmtKind::Expr(self.expr(expr))),
        }
    }

    /// Whether `target = value` re-assigns a slot to its own
    /// displayed name (rendered empty by the token printer).
    pub(super) fn is_self_slot_assign(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<&str>,
    ) -> bool {
        if compound.is_some() {
            return false;
        }
        let Some(value) = value else {
            return false;
        };
        let ExprKind::Slot { display, .. } = &target.kind else {
            return false;
        };
        Self::render_expr(&self.expr(value)) == display.as_ref()
    }

    /// `var _temp_N[:ty] = value` from a temp-declaration header.
    pub(super) fn temp_decl_stmt(
        &self,
        _stmt: &Stmt,
        header: &str,
        value: Option<&ExprRef>,
    ) -> ast::Stmt {
        let Some(rest) = header.strip_prefix("var ") else {
            return ast::Stmt::new(ast::StmtKind::Placeholder(format!(
                "{header}{}",
                value.map_or_else(String::new, |v| Self::render_expr(&self.expr(v)))
            )));
        };
        let rest = rest.strip_suffix(" = ").unwrap_or(rest);
        let (name_text, ty_text) = match rest.split_once(':') {
            Some((name, ty)) => (name, Some(ty)),
            None => (rest, None),
        };
        if name_text.is_empty() {
            return ast::Stmt::new(ast::StmtKind::Placeholder(format!(
                "{header}{}",
                value.map_or_else(String::new, |v| Self::render_expr(&self.expr(v)))
            )));
        }
        let init = match value {
            Some(v) if !matches!(v.kind, ExprKind::Empty) => Some(self.try_expr(v, "", false)),
            _ => None,
        };
        let binding = ast::VarBinding::new(Symbol::intern(name_text))
            .with_type(ty_text.map(names::type_ref))
            .with_init(init);
        ast::Stmt::new(ast::StmtKind::Var(ast::VarDef::new(false, vec![binding])))
    }
}
