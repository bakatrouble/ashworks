// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression lowering dispatch.

use ash_ast::as2::ast::{self as ast};

use super::Lower;
use super::names;
use super::values;
use crate::ir::{ExprKind, ExprRef};

impl Lower<'_> {
    /// Lower an IR expression to a spanless AS2 expression.
    /// Constructs without a structural mapping render through
    /// the token printer into raw text.
    pub(crate) fn expr(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Lit(lit) => values::lit_expr(lit),
            ExprKind::Local {
                reg,
                computed,
                declared_ty,
                ..
            } => {
                if declared_ty.is_some() {
                    // `var name:ty` has no expression form.
                    return self.raw_expr(expr);
                }
                match computed {
                    Some(c) if matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item") => {
                        self.expr(c)
                    }
                    _ => ast::Expr::ident(self.ctx().reg_name(*reg)),
                }
            }
            ExprKind::Slot { declared_ty, .. } if declared_ty.is_some() => self.raw_expr(expr),
            ExprKind::This { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Slot { display, .. }
            | ExprKind::FunctionRef { display, .. }
            | ExprKind::Exception { display, .. }
            | ExprKind::NameExpr { text: display, .. } => {
                names::name_expr(display).unwrap_or_else(|| Self::raw_text(display))
            }
            ExprKind::Global => ast::Expr::ident("global"),
            ExprKind::GetVariable { name, .. } => self.expr(name),
            ExprKind::Temp {
                index,
                value,
                dup,
                dup_src,
                set: false,
                ..
            } if *index == 0 && (*dup || *dup_src) => ast::Expr::pseudo_call(
                if *dup { "§§dup" } else { "§§dupsrc" },
                value.iter().map(|v| self.try_expr(v, "", false)).collect(),
            ),
            ExprKind::Temp {
                index, set: false, ..
            } => ast::Expr::ident(format!("_temp_{index}")),
            ExprKind::Paren(inner) => Self::paren(self.expr(inner)),
            ExprKind::Empty => Self::raw_text(""),
            ExprKind::Default => ast::Expr::ident("default"),
            ExprKind::Opaque { rendered, .. } => Self::raw_text(rendered),
            _ => self.raw_expr(expr),
        }
    }

    /// Raw-text expression for verbatim `text`.
    fn raw_text(text: &str) -> ast::Expr {
        ast::Expr::raw_text(text.to_string())
    }
}
