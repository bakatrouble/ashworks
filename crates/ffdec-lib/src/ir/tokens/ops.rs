// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for literal/operator expression families.

use genco_as3::Tokens;

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;

use super::super::names::PrintCtx;
use super::super::ops::{BinOp, UnOp};
use super::super::query;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{ExprKind, ExprRef, Lit, ObjectPair, TypeExpr};
use super::expr::{emit_expr, emit_try};
use super::sl;

pub(super) fn emit_lit(lit: &Lit, out: &mut Tokens) {
    match lit {
        Lit::Null => sl(out, "null"),
        Lit::Undefined => sl(out, "undefined"),
        Lit::Bool(true) => sl(out, "true"),
        Lit::Bool(false) => sl(out, "false"),
        Lit::Int(_, display, _) => out.append(display.to_string()),
        Lit::Number(v) => out.append(number_to_string(*v)),
        Lit::Float(v) => {
            out.append(number_to_string(f64::from(*v)));
            if v.is_finite() {
                sl(out, "f");
            }
        }
        Lit::Decimal(text) => out.append(text.to_string()),
        Lit::Str(s) => {
            sl(out, "\"");
            out.append(escape_action_script_string(s));
            sl(out, "\"");
        }
        Lit::NaN | Lit::DecimalNaN => sl(out, "NaN"),
        Lit::Float4(values) => {
            sl(out, "float4(");
            for (i, part) in values.iter().enumerate() {
                if i > 0 {
                    sl(out, ",");
                }
                out.append(number_to_string(f64::from(*part)));
                if part.is_finite() {
                    sl(out, "f");
                }
            }
            sl(out, ")");
        }
    }
}

pub(super) fn emit_binary(
    ctx: &PrintCtx,
    op: BinOp,
    left: &ExprRef,
    right: &ExprRef,
    out: &mut Tokens,
) {
    let prec = shape::binop_prec(op);
    if shape::wraps(left, prec, WrapSide::Left) {
        sl(out, "(");
        emit_expr(ctx, left, out);
        sl(out, ")");
    } else {
        emit_expr(ctx, left, out);
    }
    sl(out, " ");
    sl(out, op.text());
    sl(out, " ");
    if shape::wraps(right, prec, WrapSide::Right) {
        sl(out, "(");
        emit_expr(ctx, right, out);
        sl(out, ")");
    } else {
        emit_expr(ctx, right, out);
    }
}

pub(super) fn emit_unary(ctx: &PrintCtx, op: UnOp, operand: &ExprRef, out: &mut Tokens) {
    let wrap = shape::wraps(operand, Prec::Unary, WrapSide::Operand);
    match op {
        UnOp::PostInc | UnOp::PostDec => {
            emit_expr(ctx, operand, out);
            sl(out, if op == UnOp::PostInc { "++" } else { "--" });
        }
        _ => {
            sl(
                out,
                match op {
                    UnOp::Neg => "-",
                    UnOp::Plus => "+",
                    UnOp::Not => "!",
                    UnOp::BitNot => "~",
                    UnOp::TypeOf => "typeof ",
                    UnOp::PreInc => "++",
                    UnOp::PreDec => "--",
                    UnOp::PostInc | UnOp::PostDec => unreachable!(),
                },
            );
            if wrap {
                sl(out, "(");
                emit_expr(ctx, operand, out);
                sl(out, ")");
            } else {
                emit_expr(ctx, operand, out);
            }
        }
    }
}

fn emit_branch(ctx: &PrintCtx, branch: &ExprRef, out: &mut Tokens) {
    let prec = shape::precedence(branch);
    let wrap = prec >= Prec::Conditional && prec != Prec::None;
    if wrap {
        sl(out, "(");
    }
    emit_expr(ctx, branch, out);
    if wrap {
        sl(out, ")");
    }
}

pub(super) fn emit_ternar(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &ExprRef,
    else_: &ExprRef,
    out: &mut Tokens,
) {
    let wrap_cond =
        shape::precedence(cond) >= Prec::Conditional && shape::precedence(cond) != Prec::None;
    if wrap_cond {
        sl(out, "(");
    }
    emit_try(ctx, cond, "Boolean", true, out);
    if wrap_cond {
        sl(out, ")");
    }
    sl(out, " ? ");
    emit_branch(ctx, then_, out);
    sl(out, " : ");
    emit_branch(ctx, else_, out);
}

pub(super) fn emit_comma(ctx: &PrintCtx, items: &[ExprRef], parens: bool, out: &mut Tokens) {
    if items.is_empty() {
        return;
    }
    if parens {
        sl(out, "(");
    }
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            sl(out, ",");
        }
        emit_expr(ctx, item, out);
    }
    if parens {
        sl(out, ")");
    }
}

pub(super) fn emit_object(ctx: &PrintCtx, pairs: &[ObjectPair], out: &mut Tokens) {
    let single_line = pairs.len() < 2;
    sl(out, "{");
    if !single_line {
        out.indent();
    }
    for (i, pair) in pairs.iter().enumerate() {
        if i > 0 {
            sl(out, ",");
            if !single_line {
                out.push();
            }
        }
        if pair.name_paren {
            sl(out, "(");
        }
        emit_expr(ctx, &pair.name, out);
        if pair.name_paren {
            sl(out, ")");
        }
        sl(out, ":");
        if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
            sl(out, "(");
            emit_expr(ctx, &pair.value, out);
            sl(out, ")");
        } else {
            emit_expr(ctx, &pair.value, out);
        }
    }
    if !single_line {
        out.unindent();
    }
    sl(out, "}");
}

pub(super) fn emit_temp(
    ctx: &PrintCtx,
    index: i32,
    value: Option<&ExprRef>,
    dup_src: bool,
    dup: bool,
    out: &mut Tokens,
) {
    if index == 0 && dup {
        sl(out, "\u{00a7}\u{00a7}dup(");
        if let Some(v) = value {
            emit_try(ctx, v, "", false, out);
        }
        sl(out, ")");
        return;
    }
    if index == 0 && dup_src {
        sl(out, "\u{00a7}\u{00a7}dupsrc(");
        if let Some(v) = value {
            emit_try(ctx, v, "", false, out);
        }
        sl(out, ")");
        return;
    }
    out.append(format!("_temp_{index}"));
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
    out.append(ctx.reg_name(reg));
    if hide_value {
        return;
    }
    if let Some(op) = compound_op {
        sl(out, " ");
        out.append(op.to_owned());
        sl(out, "= ");
        if let Some(v) = compound_value {
            emit_expr(ctx, v, out);
        }
    } else {
        sl(out, " = ");
        if let Some(v) = value {
            emit_expr(ctx, set_value_inner(v, ty), out);
        }
    }
}

pub(super) fn emit_assign_tail(
    ctx: &PrintCtx,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    ty: Option<&TypeExpr>,
    out: &mut Tokens,
) {
    if let Some(op) = compound {
        sl(out, " ");
        out.append(op.to_owned());
        sl(out, "= ");
        if let Some(v) = value {
            emit_expr(ctx, v, out);
        }
        return;
    }
    sl(out, " = ");
    if let Some(v) = value {
        emit_expr(ctx, set_value_inner(v, ty), out);
    }
}

pub(super) fn emit_inc_amt(
    ctx: &PrintCtx,
    value: &ExprRef,
    increment: bool,
    integer: bool,
    value_is_int: bool,
    out: &mut Tokens,
) {
    if integer {
        sl(out, "int(");
    }
    if integer && !value_is_int {
        sl(out, "int(");
        emit_expr(ctx, value, out);
        sl(out, ")");
    } else if shape::precedence(value) > Prec::Additive {
        sl(out, "(");
        emit_expr(ctx, value, out);
        sl(out, ")");
    } else {
        emit_expr(ctx, value, out);
    }
    sl(out, if increment { " + 1" } else { " - 1" });
    if integer {
        sl(out, ")");
    }
}

/// Resolves the `handleSetCoerce` value (set_type_ins.rs:49-79).
pub(super) fn set_value_inner<'a>(value: &'a ExprRef, ty: Option<&TypeExpr>) -> &'a ExprRef {
    let inner = match (&value.kind, ty) {
        (
            ExprKind::Convert {
                value: inner,
                ty: ty2,
            }
            | ExprKind::Coerce {
                value: inner,
                ty: ty2,
                ..
            },
            Some(target),
        ) => {
            let type_equals = ty2.is_type_item
                && target.is_type_item
                && ty2.key.is_some()
                && ty2.key == target.key;
            let inner_unbounded = query::return_type_name(inner).is_none();
            let int_or_uint = target.is_type_item
                && ["int", "uint"].iter().any(|name| {
                    query::canonical_type_key(name).is_some_and(|k| target.key.as_ref() == Some(&k))
                });
            let inner_is_number = query::return_type_is_type_item(inner)
                && query::canonical_type_key("Number")
                    .is_some_and(|k| query::return_type_key(inner).as_ref() == Some(&k));
            if (type_equals && inner_unbounded) || (int_or_uint && inner_is_number) {
                Some(inner)
            } else {
                None
            }
        }
        _ => None,
    };
    inner.unwrap_or(value)
}

pub(super) fn needs_coerce(ctx: &PrintCtx, expr: &ExprRef, implicit_coerce: &str) -> bool {
    if implicit_coerce.is_empty() || !ctx.has_abc {
        return false;
    }
    let ret = query::return_type_name(expr);
    let ret_str_owned;
    let ret_str = if ret.is_some() && query::return_type_is_type_item(expr) {
        ret_str_owned = ret.as_deref().unwrap_or("").to_string();
        &ret_str_owned
    } else {
        ""
    };
    !(ret.is_none()
        || implicit_coerce == ret_str
        || (matches!(implicit_coerce, "int" | "uint" | "Number")
            && matches!(ret_str, "int" | "uint" | "Number"))
        || (implicit_coerce == "Boolean" && ret_str != "Function"))
}

/// Convert/Coerce display decision (convert_avm2_item.rs
/// appendTo; coerce default arm is the downcast flag).
pub(super) fn display_convert(ty: &str, value: &ExprRef, is_coerce: bool, downcast: bool) -> bool {
    let ret = query::return_type_name(value);
    let ret_is =
        |name: &str| ret.as_deref() == Some(name) && query::return_type_is_type_item(value);
    match ty {
        "Boolean" => !ret_is("Boolean"),
        "Number" => !ret_is("int") && !ret_is("Number") && !ret_is("uint"),
        "float" => !ret_is("int") && !ret_is("float") && !ret_is("uint"),
        "int" => !ret_is("int"),
        "uint" => {
            if ret_is("int")
                && let ExprKind::Lit(Lit::Int(v, _, _)) = value.kind
            {
                v < 0
            } else {
                !ret_is("uint")
            }
        }
        "String" => {
            if is_coerce {
                downcast
            } else {
                !ret_is("String") && !ret_is("null")
            }
        }
        _ => {
            if is_coerce {
                downcast
            } else {
                true
            }
        }
    }
}
