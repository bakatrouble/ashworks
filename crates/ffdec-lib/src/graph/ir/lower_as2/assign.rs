// SPDX-License-Identifier: LGPL-3.0-or-later
//! Assignment and object-literal lowering: plain and declared
//! (`var`) set forms, replicating the token printer's
//! full-form compound declarations and set-coerce elision.

use ash_ast::as2::ast::{self as ast, BinaryOperator, Declaration};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use crate::graph::ir::coerce::{resolve_set_coerce_value, strip_coerce};
use crate::graph::ir::temp_walk::temp_decl_header;
use crate::graph::ir::{BinOp, ExprKind, ExprRef, ObjectPair, Stmt, TypeExpr};

/// Compound assignment operator text to AS2 form.
pub(super) fn assign_op(text: &str) -> Option<BinaryOperator> {
    Some(match text {
        "+" => BinaryOperator::AddAssign,
        "-" => BinaryOperator::SubAssign,
        "*" => BinaryOperator::MultiplyAssign,
        "/" => BinaryOperator::DivideAssign,
        "%" => BinaryOperator::ModuloAssign,
        "&" => BinaryOperator::BitAndAssign,
        "|" => BinaryOperator::BitOrAssign,
        "^" => BinaryOperator::BitXorAssign,
        "<<" => BinaryOperator::BitShiftLeftAssign,
        ">>" => BinaryOperator::BitShiftRightAssign,
        ">>>" => BinaryOperator::BitShiftRightUnsignedAssign,
        _ => return None,
    })
}

/// Binary operator text (full-form declarations) to AS2 form.
fn binop_of(text: &str) -> Option<BinaryOperator> {
    Some(match text {
        "+" => BinaryOperator::Add,
        "-" => BinaryOperator::Sub,
        "*" => BinaryOperator::Multiply,
        "/" => BinaryOperator::Divide,
        "%" => BinaryOperator::Modulo,
        "<<" => BinaryOperator::BitShiftLeft,
        ">>" => BinaryOperator::BitShiftRight,
        ">>>" => BinaryOperator::BitShiftRightUnsigned,
        "&" => BinaryOperator::BitAnd,
        "|" => BinaryOperator::BitOr,
        "^" => BinaryOperator::BitXor,
        "==" => BinaryOperator::Equal,
        "===" => BinaryOperator::StrictEqual,
        "!=" => BinaryOperator::NotEqual,
        "!==" => BinaryOperator::StrictNotEqual,
        "<" => BinaryOperator::LessThan,
        "<=" => BinaryOperator::LessThanEqual,
        ">" => BinaryOperator::GreaterThan,
        ">=" => BinaryOperator::GreaterThanEqual,
        "&&" => BinaryOperator::LogicalAnd,
        "||" => BinaryOperator::LogicalOr,
        _ => return None,
    })
}

/// One `var` binding statement.
pub(super) fn declare_stmt(
    name: String,
    ty: Option<String>,
    init: Option<ast::Expr>,
) -> ast::Statement {
    let decl = Declaration {
        name: Spanned::new(Span::default(), name),
        value: init,
        type_name: ty.map(|ty| Spanned::new(Span::default(), ty)),
    };
    Spanned::new(
        Span::default(),
        ast::StatementKind::Declare(vec![Spanned::new(Span::default(), decl)]),
    )
}

impl Lower<'_> {
    /// Assignment expression tail value: compound text maps to
    /// an `*Assign` operator; plain values pass set-coerce
    /// elision.
    fn assign_value(
        &self,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> Option<(BinaryOperator, ast::Expr)> {
        if let Some(op) = compound {
            let op = assign_op(op)?;
            let value =
                value.map_or_else(|| ast::Expr::placeholder(String::new()), |v| self.expr(v));
            Some((op, value))
        } else {
            let value = value.map_or_else(
                || ast::Expr::placeholder(String::new()),
                |v| self.expr(resolve_set_coerce_value(v, ty)),
            );
            Some((BinaryOperator::Assign, value))
        }
    }

    /// Plain (non-declared) assignment expression lowering
    /// (`None` when the compound operator has no AS2 form).
    pub(super) fn assign(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<&str>,
        ty: Option<&TypeExpr>,
    ) -> Option<ast::Expr> {
        self.assign_value(value, compound, ty)
            .map(|(op, value)| ast::Expr::binary(op, self.expr(target), value))
    }

    /// Set-local expression lowering (non-declared forms;
    /// `None` when the compound operator has no AS2 form).
    pub(super) fn assign_local(
        &self,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
        hide_value: bool,
    ) -> Option<ast::Expr> {
        let name = self.ctx().reg_name(reg);
        if hide_value {
            return Some(ast::Expr::ident(name));
        }
        let (op_text, value) = match compound {
            Some((op, cv)) => (Some(op), cv),
            None => (None, value),
        };
        self.assign_value(value, op_text, ty)
            .map(|(op, value)| ast::Expr::binary(op, ast::Expr::ident(name), value))
    }

    /// Declared-form initializer shared by set-local and
    /// set-property declarations: the compound full form
    /// (`name op value`) when the stored value is the compound
    /// result, else the set-coerce-elided value.
    pub(super) fn declared_init(
        &self,
        name: &str,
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
                Some(ast::Expr::binary(
                    binop_of(op)?,
                    ast::Expr::ident(name.to_string()),
                    if additive { Self::paren(rhs) } else { rhs },
                ))
            }
            (Some(v), _) => Some(self.expr(resolve_set_coerce_value(v, ty))),
            (None, _) => None,
        }
    }

    /// Declared set-local statement (`var name[:ty] = value`).
    pub(super) fn declared_local_stmt(
        &self,
        _whole: &Stmt,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> ast::Statement {
        let name = self.ctx().reg_name(reg);
        let init = match self.declared_init(&name, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => {
                // Compound text with no AS2 binary form.
                Some(ast::Expr::placeholder(format!(
                    "{name} {} {}",
                    compound.map_or("", |(op, _)| op),
                    compound
                        .and_then(|(_, cv)| cv)
                        .map_or_else(String::new, |v| self.src(v))
                )))
            }
            None => None,
        };
        declare_stmt(name, ty.map(|t| self.declared_type_name(t)), init)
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
    ) -> ast::Statement {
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
            _ => self.src(target),
        };
        let init = match self.declared_init(&name_text, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => Some(ast::Expr::placeholder(format!(
                "{name_text} {} {}",
                compound.map_or("", |(op, _)| op),
                compound
                    .and_then(|(_, cv)| cv)
                    .map_or_else(String::new, |v| self.src(v))
            ))),
            None => None,
        };
        declare_stmt(name_text, ty.map(|t| self.declared_type_name(t)), init)
    }

    /// Object literal: plain keys keep their printed text
    /// (the token printer renders the name expression);
    /// parenthesized keys lower structurally.
    pub(super) fn object(&self, _whole: &ExprRef, pairs: &[ObjectPair]) -> ast::Expr {
        let mut fields: Vec<(ast::ObjectKey, ast::Expr)> = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let key = if pair.name_paren {
                ast::ObjectKey::Computed(Box::new(self.expr(&pair.name)))
            } else {
                ast::ObjectKey::Name(super::expr_source(self.ctx(), &pair.name))
            };
            let value = self.expr(&pair.value);
            let value = if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
                Self::paren(value)
            } else {
                value
            };
            fields.push((key, value));
        }
        Spanned::new(Span::default(), ast::ExprKind::InitObject(fields))
    }

    /// Expression statement, lifting declared forms (which the
    /// token printer renders as `var …`) to `Declare` statements
    /// and AS2-only declaration expressions via `decl`.
    pub(super) fn expr_stmt(&self, stmt: &Stmt, expr: &ExprRef) -> ast::Statement {
        match &expr.kind {
            ExprKind::Local {
                reg,
                declared_ty: Some(dt),
                ..
            } => declare_stmt(
                self.ctx().reg_name(*reg),
                Some(self.declared_type_name(dt)),
                None,
            ),
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => declare_stmt(display.to_string(), Some(self.declared_type_name(dt)), None),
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
            ExprKind::As2Store { .. }
            | ExprKind::As2VarDecl { .. }
            | ExprKind::As2Function { .. }
            | ExprKind::As2Class { .. }
            | ExprKind::As2Interface { .. }
            | ExprKind::As2StrictMode { .. } => self.decl_expr_stmt(stmt, expr),
            _ => Spanned::expr_stmt(self.expr(expr)),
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
        super::expr_source(self.ctx(), value) == display.as_ref()
    }

    /// `var _temp_N = value` from a temp-declaration header.
    pub(super) fn temp_decl_stmt(
        &self,
        _stmt: &Stmt,
        header: &str,
        value: Option<&ExprRef>,
    ) -> ast::Statement {
        let Some(rest) = header.strip_prefix("var ") else {
            return ast::Statement::placeholder(format!(
                "{header}{}",
                value.map_or_else(String::new, |v| self.src(v))
            ));
        };
        let rest = rest.strip_suffix(" = ").unwrap_or(rest);
        let (name_text, ty_text) = match rest.split_once(':') {
            Some((name, ty)) => (name, Some(ty.to_string())),
            None => (rest, None),
        };
        if name_text.is_empty() {
            return ast::Statement::placeholder(format!(
                "{header}{}",
                value.map_or_else(String::new, |v| self.src(v))
            ));
        }
        let init = match value {
            Some(v) if !matches!(v.kind, ExprKind::Empty) => Some(self.try_expr(v, "", false)),
            _ => None,
        };
        declare_stmt(name_text.to_string(), ty_text, init)
    }
}
