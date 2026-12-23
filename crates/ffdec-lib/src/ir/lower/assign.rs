// SPDX-License-Identifier: LGPL-3.0-or-later
//! Assignment and object-literal lowering: plain and declared
//! (`var`) set forms, replicating the token printer's
//! full-form compound declarations and set-coerce elision.

use ash_ast::as3::ast::{self as ast, AssignOp, ObjectKey};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::flash::ecma::number_to_string;
use crate::ir::temp_walk::temp_decl_header;
use crate::ir::tokens::{Printer, set_value_inner};
use crate::ir::{BinOp, ExprKind, ExprRef, Lit, ObjectPair, Stmt, TypeExpr};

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
                |v| self.expr(set_value_inner(v, ty)),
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
    fn declared_init(
        &self,
        name: Symbol,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> Option<ast::Expr> {
        match (value, compound) {
            (Some(v), Some((op, Some(compound_value))))
                if Printer::strip_coerce(v) == compound_value =>
            {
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
            (Some(v), _) => Some(self.expr(set_value_inner(v, ty))),
            (None, _) => None,
        }
    }

    /// Declared set-local statement (`var name[:ty] = value`).
    pub(super) fn declared_local_stmt(
        &self,
        whole: &Stmt,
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
            None if value.is_some() => return self.raw_stmt(whole),
            None => None,
        };
        self.var_stmt(name, ty, init)
    }

    /// Declared set-property statement (`var name[:ty] = value`
    /// over the slot/member display name).
    pub(super) fn declared_assign_stmt(
        &self,
        whole: &Stmt,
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
            _ => return self.raw_stmt(whole),
        };
        let name = Symbol::intern(&name_text);
        let init = match self.declared_init(name, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => return self.raw_stmt(whole),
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
        self.expr_text(value) == display.as_ref()
    }

    /// `var _temp_N[:ty] = value` from a temp-declaration header.
    pub(super) fn temp_decl_stmt(
        &self,
        stmt: &Stmt,
        header: &str,
        value: Option<&ExprRef>,
    ) -> ast::Stmt {
        let Some(rest) = header.strip_prefix("var ") else {
            return self.raw_stmt(stmt);
        };
        let rest = rest.strip_suffix(" = ").unwrap_or(rest);
        let (name_text, ty_text) = match rest.split_once(':') {
            Some((name, ty)) => (name, Some(ty)),
            None => (rest, None),
        };
        if name_text.is_empty() {
            return self.raw_stmt(stmt);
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
