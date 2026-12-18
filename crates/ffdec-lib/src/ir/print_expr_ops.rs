// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression printer families: literals, binary/unary,
//! ternary, object literals, temps (split of
//! `print_expr.rs`).

use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::names::PrintCtx;
use super::ops::{BinOp, UnOp};
use super::print_expr::{print_expr, print_expr_try};
use super::query;
use super::shape::{self, Prec, WrapSide};
use super::{ExprKind, ExprRef, Lit};

pub(super) fn print_lit(writer: &mut GraphTextWriter, lit: &Lit) {
    match lit {
        Lit::Null => {
            writer.append("null");
        }
        Lit::Undefined => {
            writer.append("undefined");
        }
        Lit::Bool(b) => {
            writer.append(if *b { "true" } else { "false" });
        }
        Lit::Int(_, display, _) => {
            writer.append(display);
        }
        Lit::Number(v) => {
            writer.append(&number_to_string(*v));
        }
        Lit::Float(v) => {
            writer.append(&number_to_string(f64::from(*v)));
            if v.is_finite() {
                writer.append("f");
            }
        }
        Lit::Decimal(text) => {
            writer.append(text);
        }
        Lit::Str(s) => {
            writer.append("\"");
            writer.append(&escape_action_script_string(s));
            writer.append("\"");
        }
        Lit::NaN | Lit::DecimalNaN => {
            writer.append("NaN");
        }
        Lit::Float4(values) => {
            writer.append("float4(");
            for (i, part) in values.iter().enumerate() {
                if i > 0 {
                    writer.append(",");
                }
                writer.append(&number_to_string(f64::from(*part)));
                if part.is_finite() {
                    writer.append("f");
                }
            }
            writer.append(")");
        }
    }
}

pub(super) fn print_binary(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    op: BinOp,
    left: &ExprRef,
    right: &ExprRef,
) {
    let prec = shape::binop_prec(op);
    if shape::wraps(left, prec, WrapSide::Left) {
        writer.append("(");
        print_expr(ctx, writer, left);
        writer.append(")");
    } else {
        print_expr(ctx, writer, left);
    }
    writer.append(" ");
    writer.append(op.text());
    writer.append(" ");
    if shape::wraps(right, prec, WrapSide::Right) {
        writer.append("(");
        print_expr(ctx, writer, right);
        writer.append(")");
    } else {
        print_expr(ctx, writer, right);
    }
}

pub(super) fn print_unary(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    op: UnOp,
    operand: &ExprRef,
) {
    match op {
        UnOp::PostInc | UnOp::PostDec => {
            print_expr(ctx, writer, operand);
            writer.append(if op == UnOp::PostInc { "++" } else { "--" });
        }
        _ => {
            writer.append(match op {
                UnOp::Neg => "-",
                UnOp::Plus => "+",
                UnOp::Not => "!",
                UnOp::BitNot => "~",
                UnOp::TypeOf => "typeof ",
                UnOp::PreInc => "++",
                UnOp::PreDec => "--",
                UnOp::PostInc | UnOp::PostDec => unreachable!(),
            });
            if shape::wraps(operand, Prec::Unary, WrapSide::Operand) {
                writer.append("(");
                print_expr(ctx, writer, operand);
                writer.append(")");
            } else {
                print_expr(ctx, writer, operand);
            }
        }
    }
}

pub(super) fn print_ternar(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    cond: &ExprRef,
    then_: &ExprRef,
    else_: &ExprRef,
) {
    let wrap_cond =
        shape::precedence(cond) >= Prec::Conditional && shape::precedence(cond) != Prec::None;
    if wrap_cond {
        writer.append("(");
    }
    print_expr_try(ctx, writer, cond, "Boolean", true);
    if wrap_cond {
        writer.append(")");
    }
    writer.append(" ? ");
    print_branch(ctx, writer, then_);
    writer.append(" : ");
    print_branch(ctx, writer, else_);
}

fn print_branch(ctx: &PrintCtx, writer: &mut GraphTextWriter, branch: &ExprRef) {
    let prec = shape::precedence(branch);
    let wrap = prec >= Prec::Conditional && prec != Prec::None;
    if wrap {
        writer.append("(");
    }
    print_expr(ctx, writer, branch);
    if wrap {
        writer.append(")");
    }
}

pub(super) fn print_object(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    pairs: &[super::ObjectPair],
) {
    let single_line = pairs.len() < 2;
    writer.append("{");
    if !single_line {
        writer.new_line();
        writer.indent();
    }
    for (i, pair) in pairs.iter().enumerate() {
        if i > 0 {
            writer.append(",");
            writer.new_line();
        }
        if pair.name_paren {
            writer.append("(");
        }
        print_expr(ctx, writer, &pair.name);
        if pair.name_paren {
            writer.append(")");
        }
        writer.append(":");
        if matches!(pair.value.kind, ExprKind::Conditional { .. }) {
            writer.append("(");
            print_expr(ctx, writer, &pair.value);
            writer.append(")");
        } else {
            print_expr(ctx, writer, &pair.value);
        }
    }
    if !single_line {
        writer.new_line();
        writer.unindent();
    }
    writer.append("}");
}

pub(super) fn print_temp(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    index: i32,
    value: Option<&ExprRef>,
    dup_src: bool,
    dup: bool,
) {
    if index == 0 && dup {
        writer.append("\u{00a7}\u{00a7}dup(");
        if let Some(v) = value {
            print_expr_try(ctx, writer, v, "", false);
        }
        writer.append(")");
        return;
    }
    if index == 0 && dup_src {
        writer.append("\u{00a7}\u{00a7}dupsrc(");
        if let Some(v) = value {
            print_expr_try(ctx, writer, v, "", false);
        }
        writer.append(")");
        return;
    }
    writer.append("_temp_");
    writer.append_int(index);
}

/// `handleSetCoerce` elision then value (set_type_ins.rs).
pub(super) fn print_set_value(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    value: &ExprRef,
    ty: Option<&super::TypeExpr>,
) {
    print_expr(ctx, writer, set_value_inner(value, ty));
}

/// Resolves the `handleSetCoerce` value (set_type_ins.rs:49-79).
pub(super) fn set_value_inner<'a>(value: &'a ExprRef, ty: Option<&super::TypeExpr>) -> &'a ExprRef {
    // handleSetCoerce (set_type_ins.rs:49-79): unwrap a
    // Convert/Coerce only under TypeItem identity
    // equality (`type_equals`) + unbounded-inside rules.
    // Rendered-name equality is not enough (body 97).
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

/// Shared ` op= value` / ` = value` tail (set* items).
pub(super) fn print_assign_tail(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    value: Option<&ExprRef>,
    compound: Option<&str>,
    ty: Option<&super::TypeExpr>,
    use_set_coerce: bool,
) {
    if let Some(op) = compound {
        writer.append(" ");
        writer.append(op);
        writer.append("= ");
        if let Some(v) = value {
            print_expr(ctx, writer, v);
        }
        return;
    }
    writer.append(" = ");
    if let Some(v) = value {
        if use_set_coerce {
            print_set_value(ctx, writer, v, ty);
        } else {
            print_expr(ctx, writer, v);
        }
    }
}

pub(super) fn needs_coerce(ctx: &PrintCtx, expr: &ExprRef, implicit_coerce: &str) -> bool {
    if implicit_coerce.is_empty() || !ctx.has_abc {
        return false;
    }
    let ret = query::return_type_name(expr);
    // defaults.rs return_type_name(): "" for non-TypeItem
    // return types (downcast fails), name otherwise.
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
                // Coerce has no String arm: default is
                // the downcast decision.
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

pub(super) fn print_convert_like(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    value: &ExprRef,
    ty: &str,
    is_convert: bool,
) {
    // The appendTry wrap builds a ConvertAvm2Item, whose
    // own display rule decides.
    let display = if is_convert {
        display_convert(ty, value, false, false)
    } else {
        display_convert(ty, value, true, false)
    };
    if display {
        writer.append(ty);
        writer.append("(");
        print_expr(ctx, writer, value);
        writer.append(")");
    } else {
        print_expr(ctx, writer, value);
    }
}
