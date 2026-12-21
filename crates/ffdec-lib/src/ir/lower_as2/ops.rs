// SPDX-License-Identifier: LGPL-3.0-or-later
//! Operation lowering: the `appendTry` funnel shared by the
//! call-family and statement lowering, replicating the token
//! printer's coercion decisions over the IR.

use super::Lower;
use crate::ir::tokens::{display_convert, needs_coerce};
use crate::ir::{ExprKind, ExprRef, UnOp};
use ash_ast::as2::ast::{self as ast};

impl Lower<'_> {
    /// The `appendTry` funnel: implicit coerce insertion,
    /// Boolean double-negation elision, optional paren strip.
    pub(super) fn try_expr(
        &self,
        expr: &ExprRef,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> ast::Expr {
        if implicit_coerce == "Boolean"
            && let ExprKind::Unary {
                op: UnOp::Not,
                operand: inner,
                ..
            } = &expr.kind
            && let ExprKind::Unary {
                op: UnOp::Not,
                operand: innermost,
                ..
            } = &inner.kind
        {
            return self.bool_expr(innermost);
        }
        if no_parenthesis {
            match &expr.kind {
                ExprKind::Paren(inner) => return self.try_expr(inner, "", false),
                ExprKind::Comma(items) => return self.comma(items),
                _ => {}
            }
        }
        if needs_coerce(self.ctx(), expr, implicit_coerce)
            && display_convert(implicit_coerce, expr, false, false)
        {
            return ast::Expr::call(ast::Expr::ident(implicit_coerce), vec![self.expr(expr)]);
        }
        self.expr(expr)
    }

    /// Boolean-context lowering of an expression.
    pub(super) fn bool_expr(&self, expr: &ExprRef) -> ast::Expr {
        self.try_expr(expr, "Boolean", false)
    }

    /// Comma expression (raw-text group over lowered items;
    /// the AS2 AST has no comma-expression node).
    pub(super) fn comma(&self, items: &[ExprRef]) -> ast::Expr {
        if items.is_empty() {
            return ast::Expr::raw_text(String::new());
        }
        let joined = items
            .iter()
            .map(|item| self.expr_text(item))
            .collect::<Vec<_>>()
            .join(", ");
        ast::Expr::raw_text(joined)
    }
}
