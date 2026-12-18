// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for the closed expression IR.

use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::ops::UnOp;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Expr, ExprKind, ExprRef};
use super::call::emit_call;
use super::ops::{
    display_convert, emit_assign_local, emit_assign_tail, emit_binary, emit_comma, emit_inc_amt,
    emit_lit, emit_object, emit_temp, emit_ternar, emit_unary, needs_coerce,
};
use super::{emit_args, emit_base, sl};

/// Whether `expr` recursively consists of kinds covered by the
/// token printer.
#[must_use]
pub fn supports(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Local { computed, .. } => computed.as_ref().is_none_or(|c| {
            !matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
                || supports(c)
        }),
        ExprKind::Binary { left, right, .. } => supports(left) && supports(right),
        ExprKind::Unary { operand, .. } => supports(operand),
        ExprKind::Temp {
            value,
            dup_src,
            dup,
            index,
        } => {
            if *index == 0 && (*dup || *dup_src) {
                value.as_ref().is_none_or(|v| supports(v))
            } else {
                true
            }
        }
        ExprKind::Lit(_)
        | ExprKind::This { .. }
        | ExprKind::GetLex { .. }
        | ExprKind::Slot { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::Global
        | ExprKind::Swap
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::Opaque { .. } => true,
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            name.as_ref().is_none_or(|v| supports(v))
                && namespace.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::Member { base, .. } => base.as_ref().is_none_or(|b| supports(b)),
        ExprKind::Index { base, index } => supports(base) && supports(index),
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            supports(callee) && args.iter().all(|a| supports(a))
        }
        ExprKind::CallMethod { receiver, args, .. } => {
            supports(receiver) && args.iter().all(|a| supports(a))
        }
        ExprKind::GetDefByName { name, .. }
        | ExprKind::FindProperty { name }
        | ExprKind::GetVariable { name, .. } => supports(name),
        ExprKind::SuperMember { prefix, name } => {
            prefix.as_ref().is_none_or(|p| supports(p)) && supports(name)
        }
        ExprKind::SuperCall { prefix, name, args } => {
            prefix.as_ref().is_none_or(|p| supports(p))
                && supports(name)
                && args.iter().all(|a| supports(a))
        }
        ExprKind::SuperConstruct { prefix, args } => {
            prefix.as_ref().is_none_or(|p| supports(p)) && args.iter().all(|a| supports(a))
        }
        ExprKind::Assign { target, value, .. } => {
            supports(target) && value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            value.as_ref().is_none_or(|v| supports(v))
                && compound_value.as_ref().is_none_or(|v| supports(v))
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            supports(cond) && supports(then_) && supports(else_)
        }
        ExprKind::Comma(items) => items.iter().all(|v| supports(v)),
        ExprKind::ArrayLit(values) => values.iter().all(|v| supports(v)),
        ExprKind::ObjectLit(pairs) => pairs
            .iter()
            .all(|p| supports(&p.name) && supports(&p.value)),
        ExprKind::ApplyType { object, params } => {
            supports(object) && params.iter().all(|v| supports(v))
        }
        ExprKind::Descendants { object, name } => supports(object) && supports(name),
        ExprKind::Next {
            index,
            obj,
            local_reg,
            ..
        } => supports(index) && supports(obj) && local_reg.as_ref().is_none_or(|l| supports(l)),
        ExprKind::HasNext { obj, index } => {
            obj.as_ref().is_none_or(|o| supports(o)) && index.as_ref().is_none_or(|i| supports(i))
        }
        ExprKind::CheckFilter { object } => supports(object),
        ExprKind::Pop(resolved) => resolved.as_ref().is_none_or(|v| supports(v)),
        ExprKind::Coerce { value, .. }
        | ExprKind::Convert { value, .. }
        | ExprKind::Delete { target: value }
        | ExprKind::IncAmt { value, .. }
        | ExprKind::Paren(value) => supports(value),
    }
}

/// Produces genco-as3 tokens for an expression.
#[must_use]
pub fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut out = Tokens::new();
    emit_expr(ctx, expr, &mut out);
    out
}

/// Java `appendTry` funnel: implicit coercion, Boolean
/// double-negation elision and optional parenthesis stripping.
#[must_use]
pub fn try_tokens(
    ctx: &PrintCtx,
    expr: &ExprRef,
    implicit_coerce: &str,
    no_parenthesis: bool,
) -> Tokens {
    let mut out = Tokens::new();
    emit_try(ctx, expr, implicit_coerce, no_parenthesis, &mut out);
    out
}

pub(super) fn emit_try(
    ctx: &PrintCtx,
    expr: &ExprRef,
    implicit_coerce: &str,
    no_parenthesis: bool,
    out: &mut Tokens,
) {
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
        emit_bool(ctx, innermost, out);
        return;
    }
    if no_parenthesis {
        if let ExprKind::Paren(inner) = &expr.kind {
            emit_try(ctx, inner, "", false, out);
            return;
        }
        if let ExprKind::Comma(items) = &expr.kind {
            emit_comma(ctx, items, false, out);
            return;
        }
    }
    if needs_coerce(ctx, expr, implicit_coerce) {
        let display = display_convert(implicit_coerce, expr, false, false);
        if display {
            out.append(implicit_coerce.to_owned());
            sl(out, "(");
            emit_expr(ctx, expr, out);
            sl(out, ")");
            return;
        }
    }
    emit_expr(ctx, expr, out);
}

/// Java `toStringBoolean`.
#[must_use]
pub fn expr_bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut out = Tokens::new();
    emit_bool(ctx, expr, &mut out);
    out
}

pub(super) fn emit_bool(ctx: &PrintCtx, expr: &ExprRef, out: &mut Tokens) {
    emit_try(ctx, expr, "Boolean", false, out);
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single token-emitter match over ExprKind"
)]
pub(super) fn emit_expr(ctx: &PrintCtx, expr: &ExprRef, out: &mut Tokens) {
    match &expr.kind {
        ExprKind::Lit(lit) => emit_lit(lit, out),
        ExprKind::Local { reg, computed, .. } => {
            if let Some(c) = computed
                && matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
            {
                emit_expr(ctx, c, out);
                return;
            }
            out.append(ctx.reg_name(*reg));
        }
        ExprKind::This { display, .. }
        | ExprKind::GetLex { display, .. }
        | ExprKind::Slot { display, .. }
        | ExprKind::FunctionRef { display }
        | ExprKind::NameExpr { text: display, .. } => {
            out.append(display.to_string());
        }
        ExprKind::Global => sl(out, "global"),
        ExprKind::Member {
            base,
            display,
            dot,
            null_cond,
            ..
        } => {
            if let Some(b) = base {
                emit_base(ctx, b, out);
                if *dot {
                    sl(out, if *null_cond { "?." } else { "." });
                }
            }
            out.append(display.to_string());
        }
        ExprKind::Index { base, index } => {
            emit_base(ctx, base, out);
            sl(out, "[");
            emit_expr(ctx, index, out);
            sl(out, "]");
        }
        ExprKind::Binary {
            op, left, right, ..
        } => emit_binary(ctx, *op, left, right, out),
        ExprKind::Unary { op, operand, .. } => emit_unary(ctx, *op, operand, out),
        ExprKind::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            emit_expr(ctx, target, out);
            emit_assign_tail(ctx, value.as_ref(), compound.as_deref(), ty.as_ref(), out);
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => emit_assign_local(
            ctx,
            *reg,
            value.as_ref(),
            compound_op.as_deref(),
            compound_value.as_ref(),
            ty.as_ref(),
            *hide_value,
            out,
        ),
        ExprKind::Conditional { cond, then_, else_ } => emit_ternar(ctx, cond, then_, else_, out),
        ExprKind::Comma(items) => emit_comma(ctx, items, true, out),
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => {
            if display_convert(ty.as_str(), value, true, *display_downcast) {
                out.append(ty.as_str().to_owned());
                sl(out, "(");
                emit_expr(ctx, value, out);
                sl(out, ")");
            } else {
                emit_expr(ctx, value, out);
            }
        }
        ExprKind::Convert { value, ty } => {
            if display_convert(ty.as_str(), value, false, false) {
                out.append(ty.as_str().to_owned());
                sl(out, "(");
                emit_expr(ctx, value, out);
                sl(out, ")");
            } else {
                emit_expr(ctx, value, out);
            }
        }
        ExprKind::ArrayLit(values) => {
            sl(out, "[");
            emit_args(ctx, values, out);
            sl(out, "]");
        }
        ExprKind::ObjectLit(pairs) => emit_object(ctx, pairs, out),
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => emit_temp(ctx, *index, value.as_ref(), *dup_src, *dup, out),
        ExprKind::GetVariable { name, .. } => emit_expr(ctx, name, out),
        ExprKind::Pop(resolved) => {
            if let Some(v) = resolved {
                let wrap = shape::wraps(v, Prec::Primary, WrapSide::Operand);
                if wrap {
                    sl(out, "(");
                }
                emit_expr(ctx, v, out);
                if wrap {
                    sl(out, ")");
                }
            } else {
                sl(out, "\u{00a7}\u{00a7}pop()");
            }
        }
        ExprKind::IncAmt {
            value,
            increment,
            integer,
            value_is_int,
        } => emit_inc_amt(ctx, value, *increment, *integer, *value_is_int, out),
        ExprKind::Paren(inner) => {
            sl(out, "(");
            emit_expr(ctx, inner, out);
            sl(out, ")");
        }
        ExprKind::Swap => sl(out, "\u{00a7}\u{00a7}swap()"),
        ExprKind::Default => sl(out, "default"),
        ExprKind::Empty => {}
        ExprKind::Opaque { rendered, .. } => out.append(rendered.to_string()),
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
        | ExprKind::CheckFilter { .. } => emit_call(ctx, expr, out),
    }
}
