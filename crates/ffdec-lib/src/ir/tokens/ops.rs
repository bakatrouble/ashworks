// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 tokens for literal/operator expression families.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{
    CallItem, CommaItem, ConditionalItem, GroupItem, ObjectItem, PostfixItem, PrefixItem, Tokens,
};

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

use super::super::names::PrintCtx;
use super::super::ops::{BinOp, UnOp};
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit, ObjectPair, TypeExpr};
pub(super) use super::coerce::{display_convert, needs_coerce, set_value_inner};
use super::expr::{expr_tokens, try_tokens};
use super::group_if;

/// Escaped AS2/AS3 string literal. The text is already escaped by
/// the AS escaper, so the quotes are plain leaves (genco `quoted`
/// would escape a second time).
pub(super) fn string_literal(text: &str) -> Tokens {
    let escaped = escape_action_script_string(text);
    quote!($(static_literal("\""))$escaped$(static_literal("\"")))
}

fn float_literal(value: f64) -> Tokens {
    let text = number_to_string(value);
    if value.is_finite() {
        quote!($text$(static_literal("f")))
    } else {
        quote!($text)
    }
}

pub(super) fn lit_tokens(lit: &Lit) -> Tokens {
    match lit {
        Lit::Null => quote!(null),
        Lit::Undefined => quote!(undefined),
        Lit::Bool(true) => quote!(true),
        Lit::Bool(false) => quote!(false),
        Lit::Int(_, display, _) => quote!($(&**display)),
        Lit::Number(value) => quote!($(number_to_string(*value))),
        Lit::Float(value) => float_literal(f64::from(*value)),
        Lit::Decimal(text) => quote!($(&**text)),
        Lit::Str(text) => string_literal(text),
        Lit::NaN | Lit::DecimalNaN => quote!(NaN),
        Lit::Float4(values) => {
            let parts: Vec<Tokens> = values
                .iter()
                .map(|part| float_literal(f64::from(*part)))
                .collect();
            CallItem::tokens(&quote!(float4), &parts)
        }
    }
}

pub(super) fn binary_tokens(ctx: &PrintCtx, op: BinOp, left: &ExprRef, right: &ExprRef) -> Tokens {
    let prec = shape::binop_prec(op);
    let left_t = group_if(
        shape::wraps(left, prec, WrapSide::Left),
        expr_tokens(ctx, left),
    );
    let right_t = group_if(
        shape::wraps(right, prec, WrapSide::Right),
        expr_tokens(ctx, right),
    );
    let op_text = op.text();
    quote!($left_t $op_text $right_t)
}

pub(super) fn unary_tokens(ctx: &PrintCtx, op: UnOp, operand: &ExprRef) -> Tokens {
    let operand_t = expr_tokens(ctx, operand);
    let (prefix, wrapped_prefix) = match op {
        UnOp::PostInc => return PostfixItem::tokens(&operand_t, "++"),
        UnOp::PostDec => return PostfixItem::tokens(&operand_t, "--"),
        UnOp::Neg => ("-", true),
        UnOp::Plus => ("+", true),
        UnOp::Not => ("!", true),
        UnOp::BitNot => ("~", true),
        UnOp::TypeOf => ("typeof", true),
        UnOp::PreInc => ("++", false),
        UnOp::PreDec => ("--", false),
    };
    let wrap = shape::wraps(operand, Prec::Unary, WrapSide::Operand);
    match (wrap, wrapped_prefix, op) {
        (true, true, _) => PrefixItem::tokens(prefix, &operand_t),
        (true, false, _) => {
            let group = GroupItem::tokens(&operand_t);
            quote!($prefix$group)
        }
        (false, _, UnOp::TypeOf) => quote!($prefix $operand_t),
        (false, _, _) => quote!($prefix$operand_t),
    }
}

/// Whether a ternary operand needs its own parentheses.
fn conditional_wrap(expr: &ExprRef) -> bool {
    let prec = shape::precedence(expr);
    prec >= Prec::Conditional && prec != Prec::None
}

pub(super) fn ternar_tokens(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &ExprRef,
    else_: &ExprRef,
) -> Tokens {
    let cond_t = try_tokens(ctx, cond, "Boolean", true);
    let then_t = expr_tokens(ctx, then_);
    let else_t = expr_tokens(ctx, else_);
    let (wrap_cond, wrap_then, wrap_else) = (
        conditional_wrap(cond),
        conditional_wrap(then_),
        conditional_wrap(else_),
    );
    if wrap_cond && wrap_then && wrap_else {
        return ConditionalItem::tokens(&cond_t, &then_t, &else_t);
    }
    let cond_t = group_if(wrap_cond, cond_t);
    let then_t = group_if(wrap_then, then_t);
    let else_t = group_if(wrap_else, else_t);
    quote!($cond_t ? $then_t : $else_t)
}

pub(super) fn comma_tokens(ctx: &PrintCtx, items: &[ExprRef], parens: bool) -> Tokens {
    let children: Vec<Tokens> = items.iter().map(|item| expr_tokens(ctx, item)).collect();
    if children.is_empty() {
        Tokens::new()
    } else if parens {
        CommaItem::tokens(&children)
    } else {
        quote!($(for child in children join (, ) => $child))
    }
}

pub(super) fn object_tokens(ctx: &PrintCtx, pairs: &[ObjectPair]) -> Tokens {
    let fields: Vec<(Tokens, Tokens)> = pairs
        .iter()
        .map(|pair| {
            let name = group_if(pair.name_paren, expr_tokens(ctx, &pair.name));
            let value = group_if(
                matches!(pair.value.kind, ExprKind::Conditional { .. }),
                expr_tokens(ctx, &pair.value),
            );
            (name, value)
        })
        .collect();
    ObjectItem::tokens(&fields)
}

pub(super) fn temp_tokens(
    ctx: &PrintCtx,
    index: i32,
    value: Option<&ExprRef>,
    dup_src: bool,
    dup: bool,
) -> Tokens {
    if index == 0 && (dup || dup_src) {
        let callee = if dup {
            quote!($(static_literal("§§dup")))
        } else {
            quote!($(static_literal("§§dupsrc")))
        };
        let args: Vec<Tokens> = value
            .map(|v| try_tokens(ctx, v, "", false))
            .into_iter()
            .collect();
        CallItem::tokens(&callee, &args)
    } else {
        quote!(_temp_$index)
    }
}

pub(super) fn assign_local_tokens(
    ctx: &PrintCtx,
    reg: i32,
    value: Option<&ExprRef>,
    compound: Option<(&str, Option<&ExprRef>)>,
    ty: Option<&TypeExpr>,
    hide_value: bool,
) -> Tokens {
    let name = ctx.reg_name(reg);
    if hide_value {
        quote!($name)
    } else if let Some((op, compound_value)) = compound {
        let child = compound_value.map_or_else(Tokens::new, |v| expr_tokens(ctx, v));
        quote!($name $op= $child)
    } else {
        let child = value.map_or_else(Tokens::new, |v| expr_tokens(ctx, set_value_inner(v, ty)));
        quote!($name = $child)
    }
}

/// ` = value` / ` op= value` after an assignment target.
pub(super) fn assign_tail_tokens(
    ctx: &PrintCtx,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    ty: Option<&TypeExpr>,
) -> Tokens {
    let space = static_literal(" ");
    if let Some(op) = compound {
        let child = value.map_or_else(Tokens::new, |v| expr_tokens(ctx, v));
        quote!($space$op= $child)
    } else {
        let child = value.map_or_else(Tokens::new, |v| expr_tokens(ctx, set_value_inner(v, ty)));
        quote!($space= $child)
    }
}

pub(super) fn inc_amt_tokens(
    ctx: &PrintCtx,
    value: &ExprRef,
    increment: bool,
    integer: bool,
    value_is_int: bool,
) -> Tokens {
    let value_t = expr_tokens(ctx, value);
    let op = if increment { "+" } else { "-" };
    let sum: Tokens = if integer && !value_is_int {
        let int_value = CallItem::tokens(&quote!(int), &[value_t]);
        quote!($int_value $op 1)
    } else {
        let value_t = group_if(shape::precedence(value) > Prec::Additive, value_t);
        quote!($value_t $op 1)
    };
    if integer {
        CallItem::tokens(&quote!(int), &[sum])
    } else {
        sum
    }
}
