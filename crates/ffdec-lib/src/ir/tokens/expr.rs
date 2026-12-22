// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text for the closed expression IR.

use super::super::ops::UnOp;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::ops::{display_convert, needs_coerce};
use super::printer::Printer;

impl Printer<'_> {
    /// `ty(value)` for an implicit conversion.
    fn conversion(ty: &str, inner: &str) -> String {
        format!("{ty}({inner})")
    }

    /// Java `appendTry` funnel: implicit coercion, Boolean
    /// double-negation elision and optional parenthesis stripping.
    pub(super) fn try_expr(
        &self,
        expr: &ExprRef,
        implicit_coerce: &str,
        no_parenthesis: bool,
    ) -> String {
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
                ExprKind::Comma(items) => return self.comma(items, false),
                _ => {}
            }
        }
        if needs_coerce(self.ctx, expr, implicit_coerce)
            && display_convert(implicit_coerce, expr, false, false)
        {
            let inner = self.expr(expr);
            return Self::conversion(implicit_coerce, &inner);
        }
        self.expr(expr)
    }

    /// Java `toStringBoolean`.
    pub(super) fn bool_expr(&self, expr: &ExprRef) -> String {
        self.try_expr(expr, "Boolean", false)
    }

    /// Whether a member/index base needs parentheses (`1.x` is not
    /// `(1).x`).
    pub(super) fn base_wraps(base: &ExprRef) -> bool {
        shape::wraps(base, Prec::Primary, WrapSide::Operand)
            || matches!(base.kind, ExprKind::Lit(Lit::Int(..)))
    }

    /// Text for an expression.
    pub(super) fn expr(&self, expr: &ExprRef) -> String {
        match &expr.kind {
            ExprKind::Lit(lit) => Self::lit(lit),
            ExprKind::Local {
                reg,
                computed,
                declared_ty,
                ..
            } => match declared_ty {
                Some(dt) => {
                    let name = self.ctx.reg_name(*reg);
                    let t = self.declared_type_text(dt);
                    format!("var {name}:{t}")
                }
                None => self.local(*reg, computed.as_ref()),
            },
            ExprKind::Slot {
                display,
                declared_ty: Some(dt),
                ..
            } => {
                let t = self.declared_type_text(dt);
                format!("var {display}:{t}")
            }
            ExprKind::This { display, .. }
            | ExprKind::GetLex { display, .. }
            | ExprKind::Slot { display, .. }
            | ExprKind::FunctionRef { display, .. }
            | ExprKind::NameExpr { text: display, .. }
            | ExprKind::Exception { display, .. } => display.to_string(),
            ExprKind::Global => "global".to_string(),
            ExprKind::Member {
                base,
                display,
                dot,
                null_cond,
                ..
            } => self.member(base.as_ref(), display, *dot, *null_cond),
            ExprKind::Index { base, index } => self.index(base, index),
            ExprKind::Binary {
                op, left, right, ..
            } => self.binary(*op, left, right),
            ExprKind::Unary { op, operand, .. } => self.unary(*op, operand),
            _ => self.expr_rest(expr),
        }
    }

    /// Second dispatch group of [`Self::expr`].
    fn expr_rest(&self, expr: &ExprRef) -> String {
        match &expr.kind {
            ExprKind::Assign {
                target,
                value,
                compound,
                ty,
                declared_ty,
                ..
            } => {
                if declared_ty.is_some() {
                    self.declared_assign(
                        target,
                        value.as_ref(),
                        compound.as_ref().map(|op| (op.as_ref(), value.as_ref())),
                        declared_ty.as_ref(),
                    )
                } else {
                    let tail = self.assign_tail(value.as_ref(), compound.as_deref(), ty.as_ref());
                    format!("{}{tail}", self.expr(target))
                }
            }
            ExprKind::AssignLocal {
                reg,
                value,
                compound_op,
                compound_value,
                ty,
                hide_value,
                declared_ty,
            } => self.assign_local(
                *reg,
                value.as_ref(),
                compound_op
                    .as_deref()
                    .map(|op| (op, compound_value.as_ref())),
                declared_ty.as_ref().or(ty.as_ref()),
                *hide_value,
                declared_ty.is_some(),
            ),
            ExprKind::Conditional { cond, then_, else_ } => self.ternar(cond, then_, else_),
            ExprKind::Comma(items) => self.comma(items, true),
            ExprKind::Coerce {
                value,
                ty,
                display_downcast,
            } => self.coerced(value, ty.as_str(), true, *display_downcast),
            ExprKind::Convert { value, ty } => self.coerced(value, ty.as_str(), false, false),
            ExprKind::ArrayLit(values) => {
                let elements: Vec<String> = values.iter().map(|v| self.expr(v)).collect();
                Self::array_text(&elements)
            }
            ExprKind::ObjectLit(pairs) => self.object(pairs),
            ExprKind::Temp { .. } => self.temp(expr),
            ExprKind::GetVariable { name, .. } => self.expr(name),
            ExprKind::Pop(resolved, _) => self.pop(resolved.as_ref()),
            ExprKind::IncAmt {
                value,
                increment,
                integer,
                value_is_int,
            } => self.inc_amt(value, *increment, *integer, *value_is_int),
            ExprKind::Paren(inner) => Self::group_text(&self.expr(inner)),
            ExprKind::Swap => "§§swap()".to_string(),
            ExprKind::Default => "default".to_string(),
            ExprKind::Opaque { rendered, .. } => rendered.to_string(),
            ExprKind::Filter { object, predicate } => self.filter(object, predicate),
            ExprKind::Call { .. }
            | ExprKind::CallMethod { .. }
            | ExprKind::New { .. }
            | ExprKind::GetDefByName { .. }
            | ExprKind::SuperMember { .. }
            | ExprKind::SuperCall { .. }
            | ExprKind::SuperConstruct { .. }
            | ExprKind::FindProperty { .. }
            | ExprKind::Delete { .. }
            | ExprKind::ApplyType { .. }
            | ExprKind::Descendants { .. }
            | ExprKind::Next { .. }
            | ExprKind::HasNext { .. }
            | ExprKind::CheckFilter { .. } => self.call_family(expr),
            ExprKind::As2Store { .. }
            | ExprKind::As2VarDecl { .. }
            | ExprKind::As2Function { .. }
            | ExprKind::As2Class { .. }
            | ExprKind::As2Interface { .. }
            | ExprKind::As2StrictMode { .. }
            | ExprKind::Empty => String::new(),
            _ => unreachable!("first-group variants handled by expr"),
        }
    }

    /// A local register, or its computed expression for a filter.
    fn local(&self, reg: i32, computed: Option<&ExprRef>) -> String {
        match computed {
            Some(c) if matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item") => {
                self.expr(c)
            }
            _ => self.ctx.reg_name(reg),
        }
    }

    /// `ty(value)` when the coercion is displayed, else just `value`.
    fn coerced(
        &self,
        value: &ExprRef,
        ty: &str,
        is_coerce: bool,
        display_downcast: bool,
    ) -> String {
        let inner = self.expr(value);
        if display_convert(ty, value, is_coerce, display_downcast) {
            Self::conversion(ty, &inner)
        } else {
            inner
        }
    }

    fn index(&self, base: &ExprRef, index: &ExprRef) -> String {
        let base_t = self.expr(base);
        let index_t = self.expr(index);
        if Self::base_wraps(base) {
            Self::index_text(&base_t, &index_t)
        } else {
            format!("{base_t}[{index_t}]")
        }
    }

    fn member(&self, base: Option<&ExprRef>, display: &str, dot: bool, null_cond: bool) -> String {
        let Some(base) = base else {
            return display.to_string();
        };
        let base_t = self.expr(base);
        let wrap = Self::base_wraps(base);
        match (dot, null_cond) {
            (true, false) if wrap => Self::member_text(&base_t, display),
            (true, false) => format!("{base_t}.{display}"),
            (true, true) => format!("{}?.{display}", Self::group_if(wrap, base_t)),
            (false, _) => format!("{}{display}", Self::group_if(wrap, base_t)),
        }
    }

    /// `§§pop()` or the resolved popped value.
    pub(super) fn pop(&self, resolved: Option<&ExprRef>) -> String {
        match resolved {
            Some(value) => Self::group_if(
                shape::wraps(value, Prec::Primary, WrapSide::Operand),
                self.expr(value),
            ),
            None => "§§pop()".to_string(),
        }
    }
}
