// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 tokens for the closed expression IR.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{ArrayItem, CallItem, GroupItem, IndexItem, MemberItem, Tokens};

use super::super::names::PrintCtx;
use super::super::ops::UnOp;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit};
use super::call::call_tokens;
use super::group_if;
use super::ops::{
    assign_local_tokens, assign_tail_tokens, binary_tokens, comma_tokens, display_convert,
    inc_amt_tokens, lit_tokens, needs_coerce, object_tokens, temp_tokens, ternar_tokens,
    unary_tokens,
};

pub use super::supports::supports;

/// `f(inner)` when the implicit conversion `ty(value)` is displayed.
fn conversion_tokens(ty: &str, inner: Tokens) -> Tokens {
    CallItem::tokens(&quote!($ty), &[inner])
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
        return expr_bool_tokens(ctx, innermost);
    }
    if no_parenthesis {
        match &expr.kind {
            ExprKind::Paren(inner) => return try_tokens(ctx, inner, "", false),
            ExprKind::Comma(items) => return comma_tokens(ctx, items, false),
            _ => {}
        }
    }
    if needs_coerce(ctx, expr, implicit_coerce)
        && display_convert(implicit_coerce, expr, false, false)
    {
        return conversion_tokens(implicit_coerce, expr_tokens(ctx, expr));
    }
    expr_tokens(ctx, expr)
}

/// Java `toStringBoolean`.
#[must_use]
pub fn expr_bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    try_tokens(ctx, expr, "Boolean", false)
}

/// Whether a member/index base needs parentheses (`1.x` is not
/// `(1).x`).
fn base_wraps(base: &ExprRef) -> bool {
    shape::wraps(base, Prec::Primary, WrapSide::Operand)
        || matches!(base.kind, ExprKind::Lit(Lit::Int(..)))
}

/// Produces genco-as3 tokens for an expression.
#[must_use]
pub fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    match &expr.kind {
        ExprKind::Lit(lit) => lit_tokens(lit),
        ExprKind::Local { reg, computed, .. } => local_tokens(ctx, *reg, computed.as_ref()),
        ExprKind::This { display, .. }
        | ExprKind::GetLex { display, .. }
        | ExprKind::Slot { display, .. }
        | ExprKind::FunctionRef { display }
        | ExprKind::NameExpr { text: display, .. } => quote!($(&**display)),
        ExprKind::Global => quote!(global),
        ExprKind::Member {
            base,
            display,
            dot,
            null_cond,
            ..
        } => member_tokens(ctx, base.as_ref(), display, *dot, *null_cond),
        ExprKind::Index { base, index } => index_tokens(ctx, base, index),
        ExprKind::Binary {
            op, left, right, ..
        } => binary_tokens(ctx, *op, left, right),
        ExprKind::Unary { op, operand, .. } => unary_tokens(ctx, *op, operand),
        ExprKind::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            quote!($(expr_tokens(ctx, target))$(assign_tail_tokens(ctx, value.as_ref(), compound.as_deref(), ty.as_ref())))
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => assign_local_tokens(
            ctx,
            *reg,
            value.as_ref(),
            compound_op
                .as_deref()
                .map(|op| (op, compound_value.as_ref())),
            ty.as_ref(),
            *hide_value,
        ),
        ExprKind::Conditional { cond, then_, else_ } => ternar_tokens(ctx, cond, then_, else_),
        ExprKind::Comma(items) => comma_tokens(ctx, items, true),
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => coerced_tokens(ctx, value, ty.as_str(), true, *display_downcast),
        ExprKind::Convert { value, ty } => coerced_tokens(ctx, value, ty.as_str(), false, false),
        ExprKind::ArrayLit(values) => {
            let elements: Vec<Tokens> = values.iter().map(|v| expr_tokens(ctx, v)).collect();
            ArrayItem::tokens(&elements)
        }
        ExprKind::ObjectLit(pairs) => object_tokens(ctx, pairs),
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => temp_tokens(ctx, *index, value.as_ref(), *dup_src, *dup),
        ExprKind::GetVariable { name, .. } => expr_tokens(ctx, name),
        ExprKind::Pop(resolved) => pop_tokens(ctx, resolved.as_ref()),
        ExprKind::IncAmt {
            value,
            increment,
            integer,
            value_is_int,
        } => inc_amt_tokens(ctx, value, *increment, *integer, *value_is_int),
        ExprKind::Paren(inner) => GroupItem::tokens(&expr_tokens(ctx, inner)),
        ExprKind::Swap => CallItem::tokens(&quote!($(static_literal("§§swap"))), &[]),
        ExprKind::Default => quote!(default),
        ExprKind::Empty => Tokens::new(),
        ExprKind::Opaque { rendered, .. } => quote!($(&**rendered)),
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
        | ExprKind::CheckFilter { .. } => call_tokens(ctx, expr),
    }
}

/// A local register, or its computed expression for a filter.
fn local_tokens(ctx: &PrintCtx, reg: i32, computed: Option<&ExprRef>) -> Tokens {
    match computed {
        Some(c) if matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item") => {
            expr_tokens(ctx, c)
        }
        _ => quote!($(ctx.reg_name(reg))),
    }
}

/// `ty(value)` when the coercion is displayed, else just `value`.
fn coerced_tokens(
    ctx: &PrintCtx,
    value: &ExprRef,
    ty: &str,
    is_coerce: bool,
    display_downcast: bool,
) -> Tokens {
    let inner = expr_tokens(ctx, value);
    if display_convert(ty, value, is_coerce, display_downcast) {
        conversion_tokens(ty, inner)
    } else {
        inner
    }
}

fn index_tokens(ctx: &PrintCtx, base: &ExprRef, index: &ExprRef) -> Tokens {
    let base_t = expr_tokens(ctx, base);
    let index_t = expr_tokens(ctx, index);
    if base_wraps(base) {
        IndexItem::tokens(&base_t, &index_t)
    } else {
        quote!($base_t[$index_t])
    }
}

fn member_tokens(
    ctx: &PrintCtx,
    base: Option<&ExprRef>,
    display: &str,
    dot: bool,
    null_cond: bool,
) -> Tokens {
    let Some(base) = base else {
        return quote!($display);
    };
    let base_t = expr_tokens(ctx, base);
    let wrap = base_wraps(base);
    match (dot, null_cond) {
        (true, false) if wrap => MemberItem::tokens(&base_t, display),
        (true, false) => quote!($base_t.$display),
        (true, true) => quote!($(group_if(wrap, base_t))?.$display),
        (false, _) => quote!($(group_if(wrap, base_t))$display),
    }
}

/// `§§pop()` or the resolved popped value.
pub(super) fn pop_tokens(ctx: &PrintCtx, resolved: Option<&ExprRef>) -> Tokens {
    match resolved {
        Some(value) => group_if(
            shape::wraps(value, Prec::Primary, WrapSide::Operand),
            expr_tokens(ctx, value),
        ),
        None => CallItem::tokens(&quote!($(static_literal("§§pop"))), &[]),
    }
}
