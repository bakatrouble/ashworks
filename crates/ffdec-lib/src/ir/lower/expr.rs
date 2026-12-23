// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression lowering dispatch.

use ash_ast::as3::ast::{self as ast, Qualified};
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
                names::name_expr(display).unwrap_or_else(|| Self::placeholder(display))
            }
            ExprKind::NameExpr { text, .. } => {
                names::name_expr(text).unwrap_or_else(|| Self::placeholder(text))
            }
            ExprKind::Global => ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern("global"))),
            ExprKind::Member {
                base,
                display,
                dot,
                null_cond,
                ..
            } => self.member(expr, base.as_ref(), display, *dot, *null_cond),
            ExprKind::Index { base, index } => ast::Expr::spanless(ast::ExprKind::Member {
                base: Box::new(self.base(base)),
                selector: ast::Selector::spanless(ast::SelectorKind::Computed(Box::new(
                    self.expr(index),
                ))),
            }),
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
            ExprKind::Call { .. }
            | ExprKind::CallMethod { .. }
            | ExprKind::New { .. }
            | ExprKind::GetDefByName { .. }
            | ExprKind::SuperMember { .. }
            | ExprKind::SuperCall { .. }
            | ExprKind::SuperConstruct { .. }
            | ExprKind::FindProperty { .. }
            | ExprKind::ApplyType { .. }
            | ExprKind::Descendants { .. }
            | ExprKind::Next { .. }
            | ExprKind::HasNext { .. }
            | ExprKind::CheckFilter { .. }
            | ExprKind::Filter { .. }
            | ExprKind::Swap
            | ExprKind::Pop(..) => self.call_family(expr),
            ExprKind::Temp {
                index,
                value,
                dup,
                dup_src,
                set: false,
                ..
            } if *index == 0 && (*dup || *dup_src) => {
                ast::Expr::spanless(ast::ExprKind::PseudoCall {
                    name: if *dup {
                        "§§dup".to_string()
                    } else {
                        "§§dupsrc".to_string()
                    },
                    args: value.iter().map(|v| self.try_expr(v, "", false)).collect(),
                })
            }
            // Dup-source read at a nonzero temp index prints as the
            // plain temp identifier (token printer `temp` else arm).
            ExprKind::Temp {
                index, set: false, ..
            } => ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(&format!(
                "_temp_{index}"
            )))),
            _ => self.expr_rest(expr),
        }
    }

    /// Second dispatch group of [`Self::expr`].
    fn expr_rest(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Paren(inner) => {
                if let ExprKind::Comma(items) = &inner.kind {
                    // The comma's own Paren is the group.
                    self.comma(items)
                } else {
                    ast::Expr::spanless(ast::ExprKind::Paren(vec![self.expr(inner)]))
                }
            }
            ExprKind::Empty => Self::placeholder(""),
            ExprKind::Default => Self::placeholder("default"),
            ExprKind::Opaque { rendered, .. } => Self::placeholder(rendered),
            ExprKind::Binary {
                op, left, right, ..
            } => self.binary(expr, *op, left, right),
            ExprKind::Unary { op, operand, .. } => self.unary(*op, operand),
            ExprKind::Assign {
                target,
                value,
                compound,
                ty,
                declared_ty,
                ..
            } => {
                if declared_ty.is_some() {
                    // `var name:ty = …` has no expression form.
                    self.raw_expr(expr)
                } else {
                    self.assign(target, value.as_ref(), compound.as_deref(), ty.as_ref())
                        .unwrap_or_else(|| self.raw_expr(expr))
                }
            }
            _ => self.expr_rest2(expr),
        }
    }

    /// Third dispatch group of [`Self::expr`].
    fn expr_rest2(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared_ty,
            } => {
                if declared_ty.is_some() {
                    self.raw_expr(expr)
                } else {
                    self.assign_local(
                        *reg,
                        value.as_ref(),
                        compound_op
                            .as_deref()
                            .map(|op| (op, compound_value.as_ref())),
                        ty.as_ref(),
                        *hide_value,
                    )
                    .unwrap_or_else(|| self.raw_expr(expr))
                }
            }
            ExprKind::Conditional { cond, then_, else_ } => self.conditional(cond, then_, else_),
            ExprKind::Comma(items) => self.comma(items),
            ExprKind::Coerce {
                value,
                ty,
                display_downcast,
            } => self.coerced(value, ty, true, *display_downcast),
            ExprKind::Convert { value, ty } => self.coerced(value, ty, false, false),
            ExprKind::ArrayLit(values) => {
                if values.iter().any(|v| matches!(v.kind, ExprKind::Empty)) {
                    self.raw_expr(expr)
                } else {
                    ast::Expr::spanless(ast::ExprKind::Array(
                        values.iter().map(|v| self.expr(v)).collect(),
                    ))
                }
            }
            ExprKind::ObjectLit(pairs) => self.object(expr, pairs),
            ExprKind::Delete { target } => {
                ast::Expr::spanless(ast::ExprKind::Delete(Box::new(self.expr(target))))
            }
            ExprKind::IncAmt {
                value,
                increment,
                integer,
                value_is_int,
            } => self.inc_amt(value, *increment, *integer, *value_is_int),
            ExprKind::Temp {
                index,
                value,
                set: true,
                declaration: false,
                ..
            } => ast::Expr::spanless(ast::ExprKind::Assign {
                op: ast::AssignOp::Eq,
                target: Box::new(ast::Expr::spanless(ast::ExprKind::Ident(Symbol::intern(
                    &format!("_temp_{index}"),
                )))),
                value: Box::new(value.as_ref().map_or_else(
                    || ast::Expr::spanless(ast::ExprKind::Placeholder(String::new())),
                    |v| self.expr(v),
                )),
            }),
            _ => self.raw_expr(expr),
        }
    }

    /// Placeholder expression for verbatim `text`.
    fn placeholder(text: &str) -> ast::Expr {
        ast::Expr::spanless(ast::ExprKind::Placeholder(text.to_string()))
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
        let Some(base) = base else {
            return names::name_expr(display).unwrap_or_else(|| Self::placeholder(display));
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
            if let Some(computed) = names::computed_part(rest) {
                return ast::Expr::spanless(ast::ExprKind::Qualified(Qualified {
                    qualifier: Some(Box::new(self.expr(base))),
                    name: None,
                    computed: Some(Box::new(computed)),
                    is_attr: false,
                }));
            }
            return self.raw_expr(expr);
        }
        match names::member_selector(display, dot) {
            Some(kind) => {
                // Null-conditional reads keep the `?.` guard as a
                // selector wrapper (the token printer's `(true,
                // true)` member form); the suffix form ignores it.
                let kind = if null_cond && dot {
                    ast::SelectorKind::NullCond(Box::new(kind))
                } else {
                    kind
                };
                ast::Expr::spanless(ast::ExprKind::Member {
                    base: Box::new(self.base(base)),
                    selector: ast::Selector::spanless(kind),
                })
            }
            None => self.raw_expr(expr),
        }
    }
}
