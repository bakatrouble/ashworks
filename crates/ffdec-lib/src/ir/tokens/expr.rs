// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for the closed expression IR.

use genco::quote;
use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::print_expr_ops::{display_convert, needs_coerce};
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Expr, ExprKind, ExprRef};
use super::call::call_tokens;
use super::ops::{
    assign_tail_tokens, binary_tokens, comma_tokens, inc_amt_tokens, lit_tokens, object_tokens,
    set_value_tokens, temp_tokens, ternar_tokens, unary_tokens,
};
use super::{args_tokens, base_tokens, wrap_if};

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
        ExprKind::GetDefByName { name, .. }
        | ExprKind::FindProperty { name }
        | ExprKind::GetVariable { name, .. } => supports(name),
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
    tokens_inner(ctx, expr)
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
            op: super::super::ops::UnOp::Not,
            operand: inner,
            ..
        } = &expr.kind
        && let ExprKind::Unary {
            op: super::super::ops::UnOp::Not,
            operand: innermost,
            ..
        } = &inner.kind
    {
        return expr_bool_tokens(ctx, innermost);
    }
    if no_parenthesis {
        if let ExprKind::Paren(inner) = &expr.kind {
            return try_tokens(ctx, inner, "", false);
        }
        if let ExprKind::Comma(items) = &expr.kind {
            return comma_tokens(ctx, items, false);
        }
    }
    if needs_coerce(ctx, expr, implicit_coerce) {
        let display = display_convert(implicit_coerce, expr, false, false);
        if display {
            let mut t = Tokens::new();
            t.append(implicit_coerce);
            t.append("(");
            t.append(tokens_inner(ctx, expr));
            t.append(")");
            return t;
        }
    }
    tokens_inner(ctx, expr)
}

/// Java `toStringBoolean`.
#[must_use]
pub fn expr_bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    try_tokens(ctx, expr, "Boolean", false)
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single token-printer match over ExprKind"
)]
pub(super) fn tokens_inner(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    match &expr.kind {
        ExprKind::Lit(lit) => lit_tokens(lit),
        ExprKind::Local { reg, computed, .. } => {
            if let Some(c) = computed
                && matches!(&c.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
            {
                return tokens_inner(ctx, c);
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
            let mut t = Tokens::new();
            if let Some(b) = base {
                t.append(base_tokens(ctx, b));
                if *dot {
                    t.append(if *null_cond { "?." } else { "." });
                }
            }
            let display: &str = display;
            t.append(display);
            t
        }
        ExprKind::Index { base, index } => {
            let b = base_tokens(ctx, base);
            let i = tokens_inner(ctx, index);
            let mut t = Tokens::new();
            t.append(b);
            t.append("[");
            t.append(i);
            t.append("]");
            t
        }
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
            let mut t = Tokens::new();
            t.append(tokens_inner(ctx, target));
            t.append(assign_tail_tokens(
                ctx,
                value.as_ref(),
                compound.as_deref(),
                ty.as_ref(),
            ));
            t
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => {
            let name = ctx.reg_name(*reg);
            let mut t = Tokens::new();
            t.append(name);
            if !*hide_value {
                if let Some(op) = compound_op {
                    t.append(" ");
                    let op: &str = op;
                    t.append(op);
                    t.append("= ");
                    if let Some(v) = compound_value {
                        t.append(tokens_inner(ctx, v));
                    }
                } else {
                    t.append(" = ");
                    if let Some(v) = value {
                        t.append(set_value_tokens(ctx, v, ty.as_ref()));
                    }
                }
            }
            t
        }
        ExprKind::Conditional { cond, then_, else_ } => ternar_tokens(ctx, cond, then_, else_),
        ExprKind::Comma(items) => comma_tokens(ctx, items, true),
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => {
            let display = display_convert(ty.as_str(), value, true, *display_downcast);
            if display {
                let ty_t: &str = ty.as_str();
                let mut t = Tokens::new();
                t.append(ty_t);
                t.append("(");
                t.append(tokens_inner(ctx, value));
                t.append(")");
                t
            } else {
                tokens_inner(ctx, value)
            }
        }
        ExprKind::Convert { value, ty } => {
            let display = display_convert(ty.as_str(), value, false, false);
            if display {
                let ty_t: &str = ty.as_str();
                let mut t = Tokens::new();
                t.append(ty_t);
                t.append("(");
                t.append(tokens_inner(ctx, value));
                t.append(")");
                t
            } else {
                tokens_inner(ctx, value)
            }
        }
        ExprKind::ArrayLit(values) => {
            let mut t = Tokens::new();
            t.append("[");
            t.append(args_tokens(ctx, values));
            t.append("]");
            t
        }
        ExprKind::ObjectLit(pairs) => object_tokens(ctx, pairs),
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => temp_tokens(ctx, *index, value.as_ref(), *dup_src, *dup),
        ExprKind::GetVariable { name, .. } => tokens_inner(ctx, name),
        ExprKind::Pop(resolved) => {
            if let Some(v) = resolved {
                wrap_if(
                    tokens_inner(ctx, v),
                    shape::wraps(v, Prec::Primary, WrapSide::Operand),
                )
            } else {
                let pop = "\u{00a7}\u{00a7}pop()";
                quote!($pop)
            }
        }
        ExprKind::IncAmt {
            value,
            increment,
            integer,
            value_is_int,
        } => inc_amt_tokens(ctx, value, *increment, *integer, *value_is_int),
        ExprKind::Paren(inner) => {
            let mut t = Tokens::new();
            t.append("(");
            t.append(tokens_inner(ctx, inner));
            t.append(")");
            t
        }
        ExprKind::Swap => {
            let swap = "\u{00a7}\u{00a7}swap()";
            quote!($swap)
        }
        ExprKind::Default => quote!(default),
        ExprKind::Empty => Tokens::new(),
        ExprKind::Opaque { rendered, .. } => {
            let rendered: &str = rendered;
            quote!($rendered)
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
        | ExprKind::CheckFilter { .. } => call_tokens(ctx, expr),
    }
}
