// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression lowering dispatch.

use ash_asc_parser::ast::{self as ast, Qualified};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use super::values;
use crate::ir::{ExprKind, ExprRef};

impl Lower<'_> {
    /// Lower an IR expression to a spanless asc expression.
    /// Constructs without a structural mapping yet render
    /// through the token printer into raw text.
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
                    _ => ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(
                        &self.ctx().reg_name(*reg),
                    ))),
                }
            }
            ExprKind::Slot { declared_ty, .. } if declared_ty.is_some() => self.raw_expr(expr),
            ExprKind::This { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Slot { display, .. }
            | ExprKind::FunctionRef { display, .. }
            | ExprKind::Exception { display, .. } => {
                names::name_expr(display).unwrap_or_else(|| Self::raw_text(display))
            }
            ExprKind::NameExpr { text, .. } => {
                names::name_expr(text).unwrap_or_else(|| Self::raw_text(text))
            }
            ExprKind::Global => ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern("global"))),
            ExprKind::Member {
                base,
                display,
                dot,
                null_cond,
                ..
            } => self.member(expr, base.as_ref(), display, *dot, *null_cond),
            ExprKind::GetVariable { name, .. } => self.expr(name),
            ExprKind::Temp {
                index,
                dup,
                dup_src,
                set,
                ..
            } if !set && !dup && !dup_src => ast::Expr::spanless(ast::ExprKind::Ident(
                Symbol::intern(&format!("_temp_{index}")),
            )),
            ExprKind::Paren(inner) => {
                ast::Expr::spanless(ast::ExprKind::Paren(vec![self.expr(inner)]))
            }
            ExprKind::Empty => Self::raw_text(""),
            ExprKind::Default => Self::raw_text("default"),
            ExprKind::Opaque { rendered, .. } => Self::raw_text(rendered),
            _ => self.raw_expr(expr),
        }
    }

    /// Raw-text expression for verbatim `text`.
    fn raw_text(text: &str) -> ast::Expr {
        ast::Expr::spanless(ast::ExprKind::RawText(text.to_string()))
    }

    /// Member read lowering (base/display/dot/null-cond forms).
    fn member(
        &self,
        expr: &ExprRef,
        base: Option<&ExprRef>,
        display: &str,
        dot: bool,
        null_cond: bool,
    ) -> ast::Expr {
        if null_cond {
            // No optional-chaining form in the asc AST.
            return self.raw_expr(expr);
        }
        let Some(base) = base else {
            return names::name_expr(display).unwrap_or_else(|| Self::raw_text(display));
        };
        if !dot && display.starts_with("::") {
            let rest = display.trim_start_matches(':');
            if names::is_plain_segment(rest) {
                return ast::Expr::spanless(ast::ExprKind::Qualified(Qualified {
                    qualifier: Some(Box::new(self.expr(base))),
                    name: Some(Symbol::intern(rest)),
                    computed: None,
                    is_attr: false,
                }));
            }
            return self.raw_expr(expr);
        }
        match names::member_selector(display, dot) {
            Some(kind) => ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(self.base(base)),
                selector: ast::Selector::spanless(kind),
            }),
            None => self.raw_expr(expr),
        }
    }
}
