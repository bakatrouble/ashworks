// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for the closed IR (FLEX-275 S3).
//! Incremental migration: production keeps the GraphTextWriter
//! printer until `ir::tokens` covers every expression and statement
//! kind; tests compare this token printer against the old printer
//! whitespace-normalized.

use genco::quote;
use genco::tokens::quoted;
use genco_as3::Tokens;

use crate::flash::ecma::number_to_string;

use super::names::PrintCtx;
use super::ops::UnOp;
use super::shape::{self, Prec, WrapSide};
use super::{Expr, ExprKind, ExprRef, Lit};

/// Whether `expr` (recursively) is covered by this migration slice.
#[must_use]
pub fn supports(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Local { computed, .. } => computed.as_ref().is_none_or(|c| supports(c)),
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
        | ExprKind::NameExpr { .. }
        | ExprKind::Swap
        | ExprKind::Default
        | ExprKind::Empty => true,
        ExprKind::Member { base, .. } => base.as_ref().is_none_or(|b| supports(b)),
        ExprKind::Index { base, index } => supports(base) && supports(index),
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            supports(callee) && args.iter().all(|a| supports(a))
        }
        ExprKind::CallMethod { receiver, args, .. } => {
            supports(receiver) && args.iter().all(|a| supports(a))
        }
        ExprKind::FindProperty { name } | ExprKind::GetVariable { name, .. } => supports(name),
        ExprKind::Delete { target } => supports(target),
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => supports(value),
        ExprKind::ArrayLit(values) => values.iter().all(|v| supports(v)),
        ExprKind::Pop(resolved) => resolved.as_ref().is_none_or(|v| supports(v)),
        ExprKind::Paren(inner) => supports(inner),
        _ => false,
    }
}

fn wrap_if(tokens: Tokens, wrap: bool) -> Tokens {
    if wrap { quote!(($tokens)) } else { tokens }
}

fn lit_tokens(lit: &Lit) -> Tokens {
    match lit {
        Lit::Null => quote!(null),
        Lit::Undefined => quote!(undefined),
        Lit::Bool(b) => {
            if *b {
                quote!(true)
            } else {
                quote!(false)
            }
        }
        Lit::Int(_, display, _) => quote!($(&**display)),
        Lit::Number(v) => {
            let s = number_to_string(*v);
            quote!($(&s))
        }
        Lit::Float(v) => {
            let s = number_to_string(f64::from(*v));
            if v.is_finite() {
                quote!($(&s)f)
            } else {
                quote!($(&s))
            }
        }
        Lit::Decimal(text) => quote!($(&**text)),
        Lit::Str(s) => quote!($(quoted(s.as_ref()))),
        Lit::NaN | Lit::DecimalNaN => quote!(NaN),
        Lit::Float4(values) => {
            let mut t = Tokens::new();
            t.append("float4(");
            for (i, part) in values.iter().enumerate() {
                if i > 0 {
                    t.append(",");
                }
                let s = number_to_string(f64::from(*part));
                t.append(&s);
                if part.is_finite() {
                    t.append("f");
                }
            }
            t.append(")");
            t
        }
    }
}

fn args_tokens(ctx: &PrintCtx, args: &[ExprRef]) -> Tokens {
    let mut t = Tokens::new();
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            t.append(",");
        }
        t.append(tokens_inner(ctx, arg));
    }
    t
}

fn base_tokens(ctx: &PrintCtx, base: &ExprRef) -> Tokens {
    let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    wrap_if(
        tokens_inner(ctx, base),
        shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int,
    )
}

/// Produces genco-as3 tokens for the covered subset. Unsupported
/// kinds return an empty token stream; callers gate on [`supports`].
#[must_use]
pub fn expr_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    if !supports(expr) {
        return Tokens::new();
    }
    tokens_inner(ctx, expr)
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "incremental genco token match over IR expression kinds"
)]
fn tokens_inner(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    match &expr.kind {
        ExprKind::Lit(lit) => lit_tokens(lit),
        ExprKind::Local { reg, computed, .. } => {
            if let Some(ExprKind::Opaque { name, .. }) = computed.as_ref().map(|c| &c.kind)
                && name.as_ref() == "FilterAvm2Item"
            {
                return tokens_inner(ctx, computed.as_ref().unwrap_or(expr));
            }
            let name = ctx.reg_name(*reg);
            quote!($(&name))
        }
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => {
            if *index == 0 && *dup {
                let mut t = Tokens::new();
                t.append("\u{00a7}\u{00a7}dup(");
                if let Some(v) = value {
                    t.append(tokens_inner(ctx, v));
                }
                t.append(")");
                return t;
            }
            if *index == 0 && *dup_src {
                let mut t = Tokens::new();
                t.append("\u{00a7}\u{00a7}dupsrc(");
                if let Some(v) = value {
                    t.append(tokens_inner(ctx, v));
                }
                t.append(")");
                return t;
            }
            let name = format!("_temp_{index}");
            quote!($(&name))
        }
        ExprKind::Binary {
            op, left, right, ..
        } => {
            let prec = shape::binop_prec(*op);
            let l = wrap_if(
                tokens_inner(ctx, left),
                shape::wraps(left, prec, WrapSide::Left),
            );
            let r = wrap_if(
                tokens_inner(ctx, right),
                shape::wraps(right, prec, WrapSide::Right),
            );
            let op_text = op.text();
            quote!($l $op_text $r)
        }
        ExprKind::Unary { op, operand, .. } => {
            let child = tokens_inner(ctx, operand);
            let wrapped = shape::wraps(operand, Prec::Unary, WrapSide::Operand);
            let operand_tokens = wrap_if(child, wrapped);
            match op {
                UnOp::Neg => quote!(-$operand_tokens),
                UnOp::Plus => quote!(+$operand_tokens),
                UnOp::Not => quote!(!$operand_tokens),
                UnOp::BitNot => quote!(~$operand_tokens),
                UnOp::TypeOf => quote!(typeof $operand_tokens),
                UnOp::PreInc => quote!(++$operand_tokens),
                UnOp::PreDec => quote!(--$operand_tokens),
                UnOp::PostInc => quote!($operand_tokens++),
                UnOp::PostDec => quote!($operand_tokens--),
            }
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
        ExprKind::Call { callee, args } => {
            let is_new_fn = matches!(callee.kind, ExprKind::FunctionRef { .. });
            let c = if shape::precedence(callee) > Prec::Primary || is_new_fn {
                wrap_if(tokens_inner(ctx, callee), true)
            } else {
                tokens_inner(ctx, callee)
            };
            let mut t = Tokens::new();
            t.append(c);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => {
            let mut t = Tokens::new();
            t.append(base_tokens(ctx, receiver));
            t.append(".");
            let method: &str = method;
            t.append(method);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::New { callee, args } => {
            let mut t = Tokens::new();
            t.append("new ");
            if matches!(callee.kind, ExprKind::FunctionRef { .. }) {
                t.append(tokens_inner(ctx, callee));
                return t;
            }
            let callee_is_call = matches!(
                callee.kind,
                ExprKind::Call { .. } | ExprKind::CallMethod { .. }
            );
            let c = if shape::precedence(callee) > Prec::Primary || callee_is_call {
                wrap_if(tokens_inner(ctx, callee), true)
            } else {
                tokens_inner(ctx, callee)
            };
            t.append(c);
            t.append("(");
            t.append(args_tokens(ctx, args));
            t.append(")");
            t
        }
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => {
            let display =
                super::print_expr_ops::display_convert(ty.as_str(), value, true, *display_downcast);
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
            let display = super::print_expr_ops::display_convert(ty.as_str(), value, false, false);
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
        ExprKind::Paren(inner) => {
            let mut t = Tokens::new();
            t.append("(");
            t.append(tokens_inner(ctx, inner));
            t.append(")");
            t
        }
        _ => Tokens::new(),
    }
}
