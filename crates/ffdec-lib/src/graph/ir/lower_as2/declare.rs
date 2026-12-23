// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declared-form expression builders (`var name[:ty] = …` in
//! expression position) and the AS2 store-expression lowering
//! (split from `assign`/`decl` for the layout limit).

use ash_ast::as2::ast::{self as ast, Declaration};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::assign::assign_op;
use crate::graph::ir::coerce::resolve_set_coerce_value;
use crate::graph::ir::{ExprKind, ExprRef, TypeExpr};

/// One `var` binding in expression position.
pub(super) fn declare_expr(name: String, ty: Option<String>, init: Option<ast::Expr>) -> ast::Expr {
    let decl = Declaration {
        name: Spanned::new(Span::default(), name),
        value: init,
        type_name: ty.map(|ty| Spanned::new(Span::default(), ty)),
    };
    Spanned::new(
        Span::default(),
        ast::ExprKind::Declare(Box::new(Spanned::new(Span::default(), decl))),
    )
}

impl Lower<'_> {
    /// Declared set-local expression (`var name[:ty] = …` in
    /// expression position; unknown compound operators keep
    /// the composed init text as a raw-text initializer).
    pub(super) fn declared_local_expr(
        &self,
        reg: i32,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> ast::Expr {
        let name = self.ctx().reg_name(reg);
        let init = match self.declared_init(&name, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => Some(ast::Expr::placeholder(format!(
                "{name} {} {}",
                compound.map_or("", |(op, _)| op),
                compound
                    .and_then(|(_, cv)| cv)
                    .map_or_else(String::new, |v| self.src(v))
            ))),
            None => None,
        };
        declare_expr(name, ty.map(|t| self.declared_type_name(t)), init)
    }

    /// Declared set-property expression (`var name[:ty] = …`
    /// over the slot/member display name).
    pub(super) fn declared_assign_expr(
        &self,
        target: &ExprRef,
        value: Option<&ExprRef>,
        compound: Option<(&str, Option<&ExprRef>)>,
        ty: Option<&TypeExpr>,
    ) -> ast::Expr {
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
            _ => super::expr_source(self.ctx(), target),
        };
        let init = match self.declared_init(&name, value, compound, ty) {
            Some(init) => Some(init),
            None if value.is_some() => Some(ast::Expr::placeholder(format!(
                "{name} {} {}",
                compound.map_or("", |(op, _)| op),
                compound
                    .and_then(|(_, cv)| cv)
                    .map_or_else(String::new, |v| self.src(v))
            ))),
            None => None,
        };
        declare_expr(name, ty.map(|t| self.declared_type_name(t)), init)
    }
}

/// Arguments for [`store_kind`].
pub(super) struct StoreKindInputs<'a> {
    pub lower: &'a Lower<'a>,
    pub name: &'a str,
    pub define: bool,
    pub temporary: bool,
    pub hide_value: bool,
    pub value: Option<&'a ExprRef>,
    pub compound: Option<&'a str>,
    pub compound_value: Option<&'a ExprRef>,
}

pub(super) fn store_kind(args: &StoreKindInputs) -> ast::Expr {
    let StoreKindInputs {
        lower,
        name,
        define,
        temporary,
        hide_value,
        value,
        compound,
        compound_value,
    } = *args;
    if temporary {
        return value.map_or_else(|| ast::Expr::placeholder(String::new()), |v| lower.expr(v));
    }
    if define {
        // `var name …` in expression position (compound
        // full form via the shared declared initializer).
        let init = if hide_value {
            None
        } else {
            match lower.declared_init(name, value, compound.map(|op| (op, compound_value)), None) {
                Some(init) => Some(init),
                None if value.is_some() => Some(ast::Expr::placeholder(format!(
                    "{name} {} {}",
                    compound.unwrap_or(""),
                    compound_value.map_or_else(String::new, |v| lower.src(v))
                ))),
                None => None,
            }
        };
        return declare_expr(name.to_string(), None, init);
    }
    match (compound, value) {
        (Some(op), _) => match assign_op(op) {
            Some(op) => ast::Expr::binary(
                op,
                ast::Expr::ident(name),
                compound_value
                    .map_or_else(|| ast::Expr::placeholder(String::new()), |v| lower.expr(v)),
            ),
            None => ast::Expr::placeholder(format!(
                "{name} {op}= {}",
                compound_value.map_or_else(String::new, |v| lower.src(v))
            )),
        },
        (None, Some(value)) if !hide_value => ast::Expr::binary(
            ast::BinaryOperator::Assign,
            ast::Expr::ident(name),
            lower.expr(resolve_set_coerce_value(value, None)),
        ),
        (None, _) => ast::Expr::ident(name),
    }
}
