// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for the closed expression IR.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{ArrayItem, CallItem, GroupItem, IndexItem, MemberItem, Tokens};

use super::super::names::PrintCtx;
use super::super::ops::UnOp;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::call::emit_call;
use super::ops::{
    display_convert, emit_assign_local, emit_assign_tail, emit_binary, emit_comma, emit_inc_amt,
    emit_lit, emit_object, emit_temp, emit_ternar, emit_unary, needs_coerce,
};

pub use super::supports::supports;

/// Produces genco-as3 tokens for an expression.
#[must_use]
pub fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_expr(ctx, expr, &mut tokens);
    tokens
}

fn child_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    expr_tokens(ctx, expr)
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
    let mut tokens = Tokens::new();
    emit_try(ctx, expr, implicit_coerce, no_parenthesis, &mut tokens);
    tokens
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
    if needs_coerce(ctx, expr, implicit_coerce)
        && display_convert(implicit_coerce, expr, false, false)
    {
        let callee: Tokens = quote!($implicit_coerce);
        let arg = child_tokens(ctx, expr);
        out.append(CallItem::tokens(&callee, &[arg]));
        return;
    }
    emit_expr(ctx, expr, out);
}

/// Java `toStringBoolean`.
#[must_use]
pub fn expr_bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_bool(ctx, expr, &mut tokens);
    tokens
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
    let result: Tokens = match &expr.kind {
        ExprKind::Lit(lit) => {
            let mut tokens = Tokens::new();
            emit_lit(lit, &mut tokens);
            tokens
        }
        ExprKind::Local { reg, computed, .. } => {
            if let Some(c) = computed
                && matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
            {
                return emit_expr(ctx, c, out);
            }
            let name = ctx.reg_name(*reg);
            quote!($(&name))
        }
        ExprKind::This { display, .. }
        | ExprKind::GetLex { display, .. }
        | ExprKind::Slot { display, .. }
        | ExprKind::FunctionRef { display }
        | ExprKind::NameExpr { text: display, .. } => {
            let text: &str = display;
            quote!($text)
        }
        ExprKind::Global => quote!(global),
        ExprKind::Member {
            base,
            display,
            dot,
            null_cond,
            ..
        } => {
            let text: &str = display;
            if let Some(b) = base {
                let inner = child_tokens(ctx, b);
                let is_int = matches!(b.kind, ExprKind::Lit(Lit::Int(..)));
                let wrap = shape::wraps(b, Prec::Primary, WrapSide::Operand) || is_int;
                if *dot && !*null_cond && wrap {
                    return out.append(MemberItem::tokens(&inner, text));
                }
                let base_t = if wrap {
                    GroupItem::tokens(&inner)
                } else {
                    inner
                };
                if *dot {
                    let sep: Tokens = if *null_cond { quote!(?.) } else { quote!(.) };
                    quote!($(&base_t)$(&sep)$text)
                } else {
                    quote!($(&base_t)$text)
                }
            } else {
                quote!($text)
            }
        }
        ExprKind::Index { base, index } => {
            let inner = child_tokens(ctx, base);
            let index_t = child_tokens(ctx, index);
            let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
            let wrap = shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int;
            if wrap {
                IndexItem::tokens(&inner, &index_t)
            } else {
                quote!($(&inner)[$(&index_t)])
            }
        }
        ExprKind::Binary {
            op, left, right, ..
        } => {
            let mut tokens = Tokens::new();
            emit_binary(ctx, *op, left, right, &mut tokens);
            tokens
        }
        ExprKind::Unary { op, operand, .. } => {
            let mut tokens = Tokens::new();
            emit_unary(ctx, *op, operand, &mut tokens);
            tokens
        }
        ExprKind::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            let target_t = child_tokens(ctx, target);
            let mut tail_t = Tokens::new();
            emit_assign_tail(
                ctx,
                value.as_ref(),
                compound.as_deref(),
                ty.as_ref(),
                &mut tail_t,
            );
            quote!($(&target_t)$(&tail_t))
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => {
            let mut tokens = Tokens::new();
            emit_assign_local(
                ctx,
                *reg,
                value.as_ref(),
                compound_op.as_deref(),
                compound_value.as_ref(),
                ty.as_ref(),
                *hide_value,
                &mut tokens,
            );
            tokens
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            let mut tokens = Tokens::new();
            emit_ternar(ctx, cond, then_, else_, &mut tokens);
            tokens
        }
        ExprKind::Comma(items) => {
            let mut tokens = Tokens::new();
            emit_comma(ctx, items, true, &mut tokens);
            tokens
        }
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => {
            let inner = child_tokens(ctx, value);
            if display_convert(ty.as_str(), value, true, *display_downcast) {
                let callee: Tokens = quote!($(ty.as_str()));
                CallItem::tokens(&callee, &[inner])
            } else {
                inner
            }
        }
        ExprKind::Convert { value, ty } => {
            let inner = child_tokens(ctx, value);
            if display_convert(ty.as_str(), value, false, false) {
                let callee: Tokens = quote!($(ty.as_str()));
                CallItem::tokens(&callee, &[inner])
            } else {
                inner
            }
        }
        ExprKind::ArrayLit(values) => {
            let elements: Vec<Tokens> = values
                .iter()
                .map(|value| child_tokens(ctx, value))
                .collect();
            ArrayItem::tokens(&elements)
        }
        ExprKind::ObjectLit(pairs) => {
            let mut tokens = Tokens::new();
            emit_object(ctx, pairs, &mut tokens);
            tokens
        }
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => {
            let mut tokens = Tokens::new();
            emit_temp(ctx, *index, value.as_ref(), *dup_src, *dup, &mut tokens);
            tokens
        }
        ExprKind::GetVariable { name, .. } => child_tokens(ctx, name),
        ExprKind::Pop(resolved) => {
            if let Some(v) = resolved {
                let inner = child_tokens(ctx, v);
                if shape::wraps(v, Prec::Primary, WrapSide::Operand) {
                    GroupItem::tokens(&inner)
                } else {
                    inner
                }
            } else {
                let callee: Tokens = quote!($(static_literal("§§pop")));
                CallItem::tokens(&callee, &[])
            }
        }
        ExprKind::IncAmt {
            value,
            increment,
            integer,
            value_is_int,
        } => {
            let mut tokens = Tokens::new();
            emit_inc_amt(ctx, value, *increment, *integer, *value_is_int, &mut tokens);
            tokens
        }
        ExprKind::Paren(inner) => {
            let inner_t = child_tokens(ctx, inner);
            GroupItem::tokens(&inner_t)
        }
        ExprKind::Swap => {
            let callee: Tokens = quote!($(static_literal("§§swap")));
            CallItem::tokens(&callee, &[])
        }
        ExprKind::Default => quote!(default),
        ExprKind::Empty => Tokens::new(),
        ExprKind::Opaque { rendered, .. } => {
            let text: &str = rendered;
            quote!($text)
        }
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
        | ExprKind::CheckFilter { .. } => {
            let mut tokens = Tokens::new();
            emit_call(ctx, expr, &mut tokens);
            tokens
        }
    };
    out.append(result);
}
