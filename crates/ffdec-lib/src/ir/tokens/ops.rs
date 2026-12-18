// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for literal/operator expression families.

use genco::quote;
use genco_as3::Tokens;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

use super::super::names::PrintCtx;
use super::super::ops::{BinOp, UnOp};
use super::super::print_expr_ops::set_value_inner;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit, ObjectPair};
use super::expr::tokens_inner;
use super::{expr_bool_tokens, try_tokens, wrap_if};

pub(super) fn lit_tokens(lit: &Lit) -> Tokens {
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
        Lit::Str(s) => {
            let escaped = escape_action_script_string(s);
            let mut t = Tokens::new();
            t.append("\"");
            t.append(escaped);
            t.append("\"");
            t
        }
        Lit::NaN | Lit::DecimalNaN => quote!(NaN),
        Lit::Float4(values) => {
            let mut t = Tokens::new();
            t.append("float4(");
            for (i, part) in values.iter().enumerate() {
                if i > 0 {
                    t.append(",");
                }
                let s = number_to_string(f64::from(*part));
                t.append(escaped_number(&s, part.is_finite()));
            }
            t.append(")");
            t
        }
    }
}

fn escaped_number(s: &str, finite: bool) -> String {
    if finite {
        format!("{s}f")
    } else {
        s.to_owned()
    }
}

pub(super) fn binary_tokens(ctx: &PrintCtx, op: BinOp, left: &ExprRef, right: &ExprRef) -> Tokens {
    let prec = shape::binop_prec(op);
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

pub(super) fn unary_tokens(ctx: &PrintCtx, op: UnOp, operand: &ExprRef) -> Tokens {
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

fn branch_tokens(ctx: &PrintCtx, branch: &ExprRef) -> Tokens {
    let prec = shape::precedence(branch);
    let wrap = prec >= Prec::Conditional && prec != Prec::None;
    wrap_if(tokens_inner(ctx, branch), wrap)
}

pub(super) fn ternar_tokens(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &ExprRef,
    else_: &ExprRef,
) -> Tokens {
    let wrap_cond =
        shape::precedence(cond) >= Prec::Conditional && shape::precedence(cond) != Prec::None;
    let c = wrap_if(try_tokens(ctx, cond, "Boolean", true), wrap_cond);
    let t = branch_tokens(ctx, then_);
    let e = branch_tokens(ctx, else_);
    quote!($c ? $t : $e)
}

pub(super) fn comma_tokens(ctx: &PrintCtx, items: &[ExprRef], parens: bool) -> Tokens {
    if items.is_empty() {
        return Tokens::new();
    }
    let mut inner = Tokens::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            inner.append(",");
        }
        inner.append(tokens_inner(ctx, item));
    }
    wrap_if(inner, parens)
}

pub(super) fn object_tokens(ctx: &PrintCtx, pairs: &[ObjectPair]) -> Tokens {
    let single_line = pairs.len() < 2;
    let mut t = Tokens::new();
    t.append("{");
    if !single_line {
        t.indent();
    }
    for (i, pair) in pairs.iter().enumerate() {
        if i > 0 {
            t.append(",");
            t.push();
        }
        if pair.name_paren {
            t.append("(");
        }
        t.append(tokens_inner(ctx, &pair.name));
        if pair.name_paren {
            t.append(")");
        }
        t.append(":");
        if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
            t.append("(");
            t.append(tokens_inner(ctx, &pair.value));
            t.append(")");
        } else {
            t.append(tokens_inner(ctx, &pair.value));
        }
    }
    if !single_line {
        t.unindent();
        t.push();
    }
    t.append("}");
    t
}

pub(super) fn temp_tokens(
    ctx: &PrintCtx,
    index: i32,
    value: Option<&ExprRef>,
    dup_src: bool,
    dup: bool,
) -> Tokens {
    if index == 0 && dup {
        let mut t = Tokens::new();
        t.append("\u{00a7}\u{00a7}dup(");
        if let Some(v) = value {
            t.append(try_tokens(ctx, v, "", false));
        }
        t.append(")");
        return t;
    }
    if index == 0 && dup_src {
        let mut t = Tokens::new();
        t.append("\u{00a7}\u{00a7}dupsrc(");
        if let Some(v) = value {
            t.append(try_tokens(ctx, v, "", false));
        }
        t.append(")");
        return t;
    }
    let name = format!("_temp_{index}");
    quote!($(&name))
}

pub(super) fn assign_local_tokens(
    ctx: &PrintCtx,
    reg: i32,
    value: Option<&ExprRef>,
    compound_op: Option<&str>,
    compound_value: Option<&ExprRef>,
    ty: Option<&super::super::TypeExpr>,
    hide_value: bool,
) -> Tokens {
    let name = ctx.reg_name(reg);
    let mut t = Tokens::new();
    t.append(name);
    if hide_value {
        return t;
    }
    if let Some(op) = compound_op {
        t.append(" ");
        t.append(op);
        t.append("= ");
        if let Some(v) = compound_value {
            t.append(tokens_inner(ctx, v));
        }
    } else {
        t.append(" = ");
        if let Some(v) = value {
            t.append(set_value_tokens(ctx, v, ty));
        }
    }
    t
}

pub(super) fn set_value_tokens(
    ctx: &PrintCtx,
    value: &ExprRef,
    ty: Option<&super::super::TypeExpr>,
) -> Tokens {
    tokens_inner(ctx, set_value_inner(value, ty))
}

pub(super) fn assign_tail_tokens(
    ctx: &PrintCtx,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    ty: Option<&super::super::TypeExpr>,
) -> Tokens {
    let mut t = Tokens::new();
    if let Some(op) = compound {
        t.append(" ");
        t.append(op);
        t.append("= ");
        if let Some(v) = value {
            t.append(tokens_inner(ctx, v));
        }
        return t;
    }
    t.append(" = ");
    if let Some(v) = value {
        t.append(set_value_tokens(ctx, v, ty));
    }
    t
}

pub(super) fn inc_amt_tokens(
    ctx: &PrintCtx,
    value: &ExprRef,
    increment: bool,
    integer: bool,
    value_is_int: bool,
) -> Tokens {
    let mut t = Tokens::new();
    if integer {
        t.append("int(");
    }
    if integer && !value_is_int {
        t.append("int(");
        t.append(tokens_inner(ctx, value));
        t.append(")");
    } else if shape::precedence(value) > Prec::Additive {
        t.append("(");
        t.append(tokens_inner(ctx, value));
        t.append(")");
    } else {
        t.append(tokens_inner(ctx, value));
    }
    t.append(if increment { " + 1" } else { " - 1" });
    if integer {
        t.append(")");
    }
    t
}

/// Boolean-context expression printing (Java `toStringBoolean`).
#[allow(dead_code, reason = "used by statement printer and tests")]
pub(super) fn bool_tokens(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    expr_bool_tokens(ctx, expr)
}
