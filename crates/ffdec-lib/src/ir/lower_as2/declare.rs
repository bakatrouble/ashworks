// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declared-form expression builders (`var name[:ty] = …` in
//! expression position) and the AS2 store-expression lowering
//! (split from `assign`/`decl` for the layout limit).

use ash_ast::as2::ast::{self as ast, Declaration};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::assign::assign_op;
use crate::ir::tokens::set_value_inner;
use crate::ir::{ExprKind, ExprRef, TypeExpr};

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
        let init = self.declared_init(&name, value, compound, ty).or_else(|| {
            self.declared_init_text(&name, value, compound, ty)
                .map(ast::Expr::raw_text)
        });
        declare_expr(name, ty.map(|t| self.declared_type_text(t)), init)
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
        let init = self.declared_init(&name, value, compound, ty).or_else(|| {
            self.declared_init_text(&name, value, compound, ty)
                .map(ast::Expr::raw_text)
        });
        declare_expr(name, ty.map(|t| self.declared_type_text(t)), init)
    }
}

/// Arguments for [`store_kind`].
pub(super) struct StoreKindArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub lower: &'a2 Lower<'a1>,
    pub whole: &'a3 ExprRef,
    pub name: &'a4 str,
    pub define: bool,
    pub temporary: bool,
    pub hide_value: bool,
    pub value: Option<&'a5 ExprRef>,
    pub compound: Option<&'a6 str>,
    pub compound_value: Option<&'a7 ExprRef>,
}

pub(super) fn store_kind(args: &StoreKindArgs<'_, '_, '_, '_, '_, '_, '_>) -> ast::Expr {
    let StoreKindArgs {
        lower,
        whole,
        name,
        define,
        temporary,
        hide_value,
        value,
        compound,
        compound_value,
    } = *args;
    if temporary {
        return value.map_or_else(|| ast::Expr::raw_text(String::new()), |v| lower.expr(v));
    }
    if define {
        if compound.is_some() {
            // `var name op= …` has no declaration form; the
            // composed store text remains the fallback.
            return lower.raw_expr(whole);
        }
        // `var name …` in expression position.
        let init = match (hide_value, value) {
            (false, Some(value)) => Some(lower.expr(set_value_inner(value, None))),
            _ => None,
        };
        return declare_expr(name.to_string(), None, init);
    }
    match (compound, value) {
        (Some(op), _) => match assign_op(op) {
            Some(op) => ast::Expr::binary(
                op,
                ast::Expr::ident(name),
                compound_value
                    .map_or_else(|| ast::Expr::raw_text(String::new()), |v| lower.expr(v)),
            ),
            None => lower.raw_expr(whole),
        },
        (None, Some(value)) if !hide_value => ast::Expr::binary(
            ast::BinaryOperator::Assign,
            ast::Expr::ident(name),
            lower.expr(set_value_inner(value, None)),
        ),
        (None, _) => ast::Expr::ident(name),
    }
}
