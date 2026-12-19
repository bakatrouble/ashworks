// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for literal/operator expression families.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{
    BinaryItem, CallItem, CommaItem, ConditionalItem, GroupItem, ObjectItem, PostfixItem,
    PrefixItem, Tokens,
};

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

use super::super::names::PrintCtx;
use super::super::ops::{BinOp, UnOp};
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit, ObjectPair, TypeExpr};
pub(super) use super::coerce::{display_convert, needs_coerce, set_value_inner};
use super::expr::{emit_expr, emit_try};

/// Escaped AS2/AS3 string literal token leaf.
pub(super) fn string_literal(text: &str) -> Tokens {
    let escaped = escape_action_script_string(text);
    quote!($(static_literal("\""))$(&escaped)$(static_literal("\"")))
}

pub(super) fn emit_lit(lit: &Lit, out: &mut Tokens) {
    let result: Tokens = match lit {
        Lit::Null => quote!(null),
        Lit::Undefined => quote!(undefined),
        Lit::Bool(true) => quote!(true),
        Lit::Bool(false) => quote!(false),
        Lit::Int(_, display, _) => {
            let text: &str = display;
            quote!($text)
        }
        Lit::Number(v) => {
            let text = number_to_string(*v);
            quote!($(&text))
        }
        Lit::Float(v) => {
            let text = number_to_string(f64::from(*v));
            if v.is_finite() {
                quote!($(&text)$(static_literal("f")))
            } else {
                quote!($(&text))
            }
        }
        Lit::Decimal(text) => {
            let text: &str = text;
            quote!($text)
        }
        Lit::Str(s) => string_literal(s),
        Lit::NaN | Lit::DecimalNaN => quote!(NaN),
        Lit::Float4(values) => {
            let parts: Vec<Tokens> = values
                .iter()
                .map(|part| {
                    let text = number_to_string(f64::from(*part));
                    if part.is_finite() {
                        quote!($(&text)$(static_literal("f")))
                    } else {
                        quote!($(&text))
                    }
                })
                .collect();
            let callee: Tokens = quote!(float4);
            CallItem::tokens(&callee, &parts)
        }
    };
    out.append(result);
}

pub(super) fn emit_binary(
    ctx: &PrintCtx,
    op: BinOp,
    left: &ExprRef,
    right: &ExprRef,
    out: &mut Tokens,
) {
    let mut left_t = Tokens::new();
    emit_expr(ctx, left, &mut left_t);
    let mut right_t = Tokens::new();
    emit_expr(ctx, right, &mut right_t);
    let prec = shape::binop_prec(op);
    let left_wrap = shape::wraps(left, prec, WrapSide::Left);
    let right_wrap = shape::wraps(right, prec, WrapSide::Right);
    let op_text = op.text();
    let result: Tokens = if left_wrap && right_wrap {
        BinaryItem::tokens(&left_t, op_text, &right_t)
    } else {
        let left_out = if left_wrap {
            GroupItem::tokens(&left_t)
        } else {
            left_t
        };
        let right_out = if right_wrap {
            GroupItem::tokens(&right_t)
        } else {
            right_t
        };
        quote!($(&left_out) $op_text $(&right_out))
    };
    out.append(result);
}

pub(super) fn emit_unary(ctx: &PrintCtx, op: UnOp, operand: &ExprRef, out: &mut Tokens) {
    let mut operand_t = Tokens::new();
    emit_expr(ctx, operand, &mut operand_t);
    let result: Tokens = match op {
        UnOp::PostInc => PostfixItem::tokens(&operand_t, "++"),
        UnOp::PostDec => PostfixItem::tokens(&operand_t, "--"),
        _ => {
            let wrap = shape::wraps(operand, Prec::Unary, WrapSide::Operand);
            let op_text = match op {
                UnOp::Neg => "-",
                UnOp::Plus => "+",
                UnOp::Not => "!",
                UnOp::BitNot => "~",
                UnOp::TypeOf => "typeof",
                UnOp::PreInc => "++",
                UnOp::PreDec => "--",
                UnOp::PostInc | UnOp::PostDec => unreachable!(),
            };
            if wrap && !matches!(op, UnOp::PreInc | UnOp::PreDec) {
                PrefixItem::tokens(op_text, &operand_t)
            } else if wrap {
                let group = GroupItem::tokens(&operand_t);
                quote!($op_text$(&group))
            } else if matches!(op, UnOp::TypeOf) {
                quote!($op_text $(&operand_t))
            } else {
                quote!($op_text$(&operand_t))
            }
        }
    };
    out.append(result);
}

pub(super) fn emit_ternar(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &ExprRef,
    else_: &ExprRef,
    out: &mut Tokens,
) {
    let mut cond_inner = Tokens::new();
    emit_try(ctx, cond, "Boolean", true, &mut cond_inner);
    let mut then_inner = Tokens::new();
    emit_expr(ctx, then_, &mut then_inner);
    let mut else_inner = Tokens::new();
    emit_expr(ctx, else_, &mut else_inner);
    let cond_prec = shape::precedence(cond);
    let wrap_cond = cond_prec >= Prec::Conditional && cond_prec != Prec::None;
    let then_prec = shape::precedence(then_);
    let wrap_then = then_prec >= Prec::Conditional && then_prec != Prec::None;
    let else_prec = shape::precedence(else_);
    let wrap_else = else_prec >= Prec::Conditional && else_prec != Prec::None;
    let result: Tokens = if wrap_cond && wrap_then && wrap_else {
        ConditionalItem::tokens(&cond_inner, &then_inner, &else_inner)
    } else {
        let cond_t = if wrap_cond {
            GroupItem::tokens(&cond_inner)
        } else {
            cond_inner
        };
        let then_t = if wrap_then {
            GroupItem::tokens(&then_inner)
        } else {
            then_inner
        };
        let else_t = if wrap_else {
            GroupItem::tokens(&else_inner)
        } else {
            else_inner
        };
        quote!($(&cond_t) ? $(&then_t) : $(&else_t))
    };
    out.append(result);
}

pub(super) fn emit_comma(ctx: &PrintCtx, items: &[ExprRef], parens: bool, out: &mut Tokens) {
    if items.is_empty() {
        return;
    }
    let children: Vec<Tokens> = items
        .iter()
        .map(|item| {
            let mut child = Tokens::new();
            emit_expr(ctx, item, &mut child);
            child
        })
        .collect();
    let result = if parens {
        CommaItem::tokens(&children)
    } else {
        let mut joined = Tokens::new();
        for (index, child) in children.into_iter().enumerate() {
            if index > 0 {
                joined.append(static_literal(", "));
            }
            joined.append(child);
        }
        joined
    };
    out.append(result);
}

pub(super) fn emit_object(ctx: &PrintCtx, pairs: &[ObjectPair], out: &mut Tokens) {
    let fields: Vec<(Tokens, Tokens)> = pairs
        .iter()
        .map(|pair| {
            let mut name = Tokens::new();
            emit_expr(ctx, &pair.name, &mut name);
            let name = if pair.name_paren {
                GroupItem::tokens(&name)
            } else {
                name
            };
            let mut value = Tokens::new();
            emit_expr(ctx, &pair.value, &mut value);
            let value = if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
                GroupItem::tokens(&value)
            } else {
                value
            };
            (name, value)
        })
        .collect();
    out.append(ObjectItem::tokens(&fields));
}

pub(super) fn emit_temp(
    ctx: &PrintCtx,
    index: i32,
    value: Option<&ExprRef>,
    dup_src: bool,
    dup: bool,
    out: &mut Tokens,
) {
    let result: Tokens = if index == 0 && (dup || dup_src) {
        let mut arg = Tokens::new();
        if let Some(v) = value {
            emit_try(ctx, v, "", false, &mut arg);
        }
        let callee: Tokens = quote!($(static_literal(if dup { "§§dup" } else { "§§dupsrc" })));
        let args = if value.is_some() {
            vec![arg]
        } else {
            Vec::new()
        };
        CallItem::tokens(&callee, &args)
    } else {
        let name = ["_temp_".to_string(), index.to_string()].concat();
        quote!($(&name))
    };
    out.append(result);
}

#[allow(clippy::too_many_arguments, reason = "assign-local IR field emission")]
pub(super) fn emit_assign_local(
    ctx: &PrintCtx,
    reg: i32,
    value: Option<&ExprRef>,
    compound_op: Option<&str>,
    compound_value: Option<&ExprRef>,
    ty: Option<&TypeExpr>,
    hide_value: bool,
    out: &mut Tokens,
) {
    let reg_name = ctx.reg_name(reg);
    let result: Tokens = if hide_value {
        quote!($(&reg_name))
    } else if let Some(op) = compound_op {
        let mut child = Tokens::new();
        if let Some(v) = compound_value {
            emit_expr(ctx, v, &mut child);
        }
        quote!($(&reg_name) $op= $(&child))
    } else {
        let mut child = Tokens::new();
        if let Some(v) = value {
            emit_expr(ctx, set_value_inner(v, ty), &mut child);
        }
        quote!($(&reg_name) = $(&child))
    };
    out.append(result);
}

pub(super) fn emit_assign_tail(
    ctx: &PrintCtx,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    ty: Option<&TypeExpr>,
    out: &mut Tokens,
) {
    let result: Tokens = if let Some(op) = compound {
        let mut child = Tokens::new();
        if let Some(v) = value {
            emit_expr(ctx, v, &mut child);
        }
        quote!($(static_literal(" "))$op= $(&child))
    } else {
        let mut child = Tokens::new();
        if let Some(v) = value {
            emit_expr(ctx, set_value_inner(v, ty), &mut child);
        }
        quote!($(static_literal(" "))= $(&child))
    };
    out.append(result);
}

pub(super) fn emit_inc_amt(
    ctx: &PrintCtx,
    value: &ExprRef,
    increment: bool,
    integer: bool,
    value_is_int: bool,
    out: &mut Tokens,
) {
    let mut value_t = Tokens::new();
    emit_expr(ctx, value, &mut value_t);
    let op = if increment { "+" } else { "-" };
    let sum: Tokens = if integer && !value_is_int {
        let int_value = {
            let callee: Tokens = quote!(int);
            CallItem::tokens(&callee, &[value_t])
        };
        quote!($(&int_value) $op 1)
    } else if shape::precedence(value) > Prec::Additive {
        let group = GroupItem::tokens(&value_t);
        quote!($(&group) $op 1)
    } else {
        quote!($(&value_t) $op 1)
    };
    let result: Tokens = if integer {
        let callee: Tokens = quote!(int);
        CallItem::tokens(&callee, &[sum])
    } else {
        sum
    };
    out.append(result);
}
