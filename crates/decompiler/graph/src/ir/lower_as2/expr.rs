// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression lowering dispatch.

use ash_ast::as2::ast::{self as ast};
use ash_ast::as2::span::{Span, Spanned};

use super::Lower;
use super::names;
use super::values;
use crate::ir::{ExprKind, ExprRef};

impl Lower<'_> {
    /// Lower an IR expression to a spanless AS2 expression.
    /// Constructs without a structural mapping render through
    /// the token printer into raw text.
    #[must_use]
    pub fn expr(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Lit(lit) => values::lit_expr(lit),
            ExprKind::Local {
                reg,
                computed,
                declared_ty,
                ..
            } => {
                if let Some(dt) = declared_ty {
                    // `var name:ty` in expression position.
                    return super::declare::declare_expr(
                        self.ctx().reg_name(*reg),
                        Some(self.declared_type_name(dt)),
                        None,
                    );
                }
                match computed {
                    Some(c) if matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item") => {
                        self.expr(c)
                    }
                    _ => ast::Expr::ident(self.ctx().reg_name(*reg)),
                }
            }
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => super::declare::declare_expr(
                display.to_string(),
                Some(self.declared_type_name(dt)),
                None,
            ),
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
            ExprKind::Global => ast::Expr::ident("global"),
            ExprKind::Member {
                base,
                display,
                dot,
                null_cond,
                name,
                ..
            } => self.member(
                expr,
                base.as_ref(),
                display,
                *dot,
                *null_cond,
                name.as_ref(),
            ),
            ExprKind::Index { base, index } => Spanned::new(
                Span::default(),
                ast::ExprKind::Field(Box::new(self.base(base)), Box::new(self.expr(index))),
            ),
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
            _ => self.binary_unary_and_member_expr(expr),
        }
    }

    /// Second dispatch group of [`Self::expr`].
    fn binary_unary_and_member_expr(&self, expr: &ExprRef) -> ast::Expr {
        match &expr.kind {
            ExprKind::Paren(inner) => {
                if let ExprKind::Comma(items) = &inner.kind {
                    // The comma's own group is the parenthesis.
                    self.comma(items)
                } else {
                    Self::paren(self.expr(inner))
                }
            }
            ExprKind::Empty => Self::placeholder(""),
            ExprKind::Default => ast::Expr::ident("default"),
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
                    self.declared_assign_expr(
                        target,
                        value.as_ref(),
                        compound.as_ref().map(|op| (op.as_ref(), value.as_ref())),
                        declared_ty.as_ref(),
                    )
                } else {
                    self.assign(target, value.as_ref(), compound.as_deref(), ty.as_ref())
                        .unwrap_or_else(|| {
                            Self::placeholder(&format!(
                                "{} {}= {}",
                                self.src(target),
                                compound.as_deref().unwrap_or(""),
                                value.as_ref().map_or_else(String::new, |v| self.src(v))
                            ))
                        })
                }
            }
            _ => self.assign_literal_conditional_expr(expr),
        }
    }

    /// Third dispatch group of [`Self::expr`].
    fn assign_literal_conditional_expr(&self, expr: &ExprRef) -> ast::Expr {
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
                    self.declared_local_expr(
                        *reg,
                        value.as_ref(),
                        compound_op
                            .as_deref()
                            .map(|op| (op, compound_value.as_ref())),
                        declared_ty.as_ref().or(ty.as_ref()),
                    )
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
                    .unwrap_or_else(|| {
                        Self::placeholder(&format!(
                            "{} {}= {}",
                            self.ctx().reg_name(*reg),
                            compound_op.as_deref().unwrap_or(""),
                            compound_value
                                .as_ref()
                                .map_or_else(String::new, |v| self.src(v))
                        ))
                    })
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
            ExprKind::ArrayLit(values) => Spanned::new(
                Span::default(),
                ast::ExprKind::InitArray(
                    values
                        .iter()
                        .map(|v| {
                            if matches!(v.kind, ExprKind::Empty) {
                                Self::placeholder("")
                            } else {
                                self.expr(v)
                            }
                        })
                        .collect(),
                ),
            ),
            ExprKind::ObjectLit(pairs) => self.object(expr, pairs),
            ExprKind::Delete { target } => Spanned::new(
                Span::default(),
                ast::ExprKind::Delete(Box::new(self.expr(target))),
            ),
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
            } => ast::Expr::binary(
                ast::BinaryOperator::Assign,
                ast::Expr::ident(format!("_temp_{index}")),
                value
                    .as_ref()
                    .map_or_else(|| ast::Expr::placeholder(String::new()), |v| self.expr(v)),
            ),
            ExprKind::Temp {
                index,
                value,
                set: true,
                declaration: true,
                ..
            } => self.temp_decl_expr(*index, value.as_ref()),
            ExprKind::As2Store { .. }
            | ExprKind::As2Function { .. }
            | ExprKind::As2StrictMode { .. } => self.as2_expr(expr),
            // AS3-only kinds never reach the AS2 lowerer.
            _ => Self::placeholder(""),
        }
    }

    /// `var _temp_N = …` declaration form in expression
    /// position (same-index chain unwrapped like the token
    /// printer).
    fn temp_decl_expr(&self, index: i32, value: Option<&ExprRef>) -> ast::Expr {
        let mut unwrapped = value;
        while let Some(v) = unwrapped {
            match &v.kind {
                ExprKind::Temp {
                    index: idx,
                    value: Some(inner),
                    ..
                } if *idx == index => unwrapped = Some(inner),
                _ => break,
            }
        }
        super::declare::declare_expr(
            format!("_temp_{index}"),
            None,
            Some(unwrapped.map_or_else(
                || ast::Expr::placeholder(String::new()),
                |v| self.try_expr(v, "", false),
            )),
        )
    }

    /// Placeholder expression for verbatim `text`.
    fn placeholder(text: &str) -> ast::Expr {
        ast::Expr::placeholder(text.to_string())
    }

    /// Member read lowering (base/display/dot/null-cond forms).
    fn member(
        &self,
        _expr: &ExprRef,
        base: Option<&ExprRef>,
        display: &str,
        dot: bool,
        null_cond: bool,
        name: Option<&ExprRef>,
    ) -> ast::Expr {
        let Some(base) = base else {
            return names::name_expr(display).unwrap_or_else(|| Self::placeholder(display));
        };
        if !dot {
            if let Some(name_expr) = name {
                return Spanned::new(
                    Span::default(),
                    ast::ExprKind::Field(Box::new(self.base(base)), Box::new(self.expr(name_expr))),
                );
            }
            if let Some(inner) = display
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                && let Some(inner_expr) = names::name_expr(inner)
            {
                return Spanned::new(
                    Span::default(),
                    ast::ExprKind::Field(Box::new(self.base(base)), Box::new(inner_expr)),
                );
            }
            return Self::placeholder(&format!("{}{display}", self.base_src(base)));
        }
        if null_cond {
            match names::null_cond_field(self.base(base), display) {
                Some(field) => return field,
                None => {
                    return Self::placeholder(&format!("{}?.{display}", self.base_src(base)));
                }
            }
        }
        match names::member_field(self.base(base), display) {
            Some(field) => field,
            None => Self::placeholder(&format!("{}.{}", self.base_src(base), display)),
        }
    }
}
