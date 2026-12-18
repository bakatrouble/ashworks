// SPDX-License-Identifier: LGPL-3.0-or-later
//! Expression printer (FLEX-275 §2A; split by node group:
//! calls/constructs/super in `print_expr_call`).
//!
//! Side-effect free: reads only `PrintCtx` (names pass
//! output) and the tree. Paren rules come from the one
//! precedence function (`shape::precedence`/`wraps`):
//! binary left `>`, right `>=`; unary operand `>`;
//! call/member base `> Primary`. Coerce insertion mirrors
//! `GraphTargetItem.appendTry` (defaults.rs:67-113)
//! without clones: the implicit-coerce context is a
//! printer parameter, materialised as a `Convert` print.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::names::PrintCtx;
use super::ops::UnOp;
use super::print_expr_call::print_call_family;
use super::print_expr_ops::{
    print_assign_tail, print_binary, print_lit, print_object, print_set_value, print_temp,
    print_ternar, print_unary,
};

use super::query;
use super::shape::{self, Prec, WrapSide};
use super::{ExprKind, ExprRef, Lit};

/// Prints an expression plainly (Java `appendTo`).
pub fn print_expr(ctx: &PrintCtx, writer: &mut GraphTextWriter, expr: &ExprRef) {
    print_expr_inner(ctx, writer, expr);
}

/// Prints as Boolean (Java `toStringBoolean`): nested-`!`
/// elision + Boolean coerce context.
pub fn print_expr_bool(ctx: &PrintCtx, writer: &mut GraphTextWriter, expr: &ExprRef) {
    print_expr_try(ctx, writer, expr, "Boolean", false);
}

/// Java `appendTry` funnel (coerce insertion; the
/// simplify branch is the shipped-default `false` in
/// `Configuration.simplifyExpressions` — callers needing
/// it run `simplify` first).
pub fn print_expr_try(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    expr: &ExprRef,
    implicit_coerce: &str,
    no_parenthesis: bool,
) {
    // NotItem Boolean elision (not_item.rs:226-246):
    // `!!x` in Boolean context prints `x` as Boolean.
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
        print_expr_bool(ctx, writer, innermost);
        return;
    }
    if no_parenthesis && matches!(expr.kind, ExprKind::Comma(_)) {
        print_comma_items(ctx, writer, expr, false);
        return;
    }
    if needs_coerce(ctx, expr, implicit_coerce) {
        // Materialise the Convert wrap (defaults.rs:87-96).
        print_convert_like(ctx, writer, expr, implicit_coerce, true);
        return;
    }
    print_expr(ctx, writer, expr);
}

fn needs_coerce(ctx: &PrintCtx, expr: &ExprRef, implicit_coerce: &str) -> bool {
    if implicit_coerce.is_empty() || !ctx.has_abc {
        return false;
    }
    let ret = query::return_type_name(expr);
    let ret_str = ret.as_deref().unwrap_or("");
    !(ret.is_none()
        || implicit_coerce == ret_str
        || (matches!(implicit_coerce, "int" | "uint" | "Number")
            && matches!(ret_str, "int" | "uint" | "Number"))
        || (implicit_coerce == "Boolean" && ret_str != "Function"))
}

/// Convert/Coerce display decision (convert_avm2_item.rs
/// appendTo; coerce default arm is the downcast flag).
fn display_convert(ty: &str, value: &ExprRef, is_coerce: bool, downcast: bool) -> bool {
    let ret = query::return_type_name(value);
    let ret_is = |name: &str| ret.as_deref() == Some(name);
    match ty {
        "Boolean" => !ret_is("Boolean"),
        "Number" => !ret_is("int") && !ret_is("Number") && !ret_is("uint"),
        "float" => !ret_is("int") && !ret_is("float") && !ret_is("uint"),
        "int" => !ret_is("int"),
        "uint" => {
            if ret_is("int")
                && let ExprKind::Lit(Lit::Int(v, _)) = value.kind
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

fn print_convert_like(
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

/// Prints a parenthesized-able base (member/call rules:
/// wrap when precedence > Primary, or integer literal).
pub fn print_base(ctx: &PrintCtx, writer: &mut GraphTextWriter, base: &ExprRef) {
    let is_int = matches!(base.kind, ExprKind::Lit(Lit::Int(..)));
    if shape::wraps(base, Prec::Primary, WrapSide::Operand) || is_int {
        writer.append("(");
        print_expr(ctx, writer, base);
        writer.append(")");
    } else {
        print_expr(ctx, writer, base);
    }
}

/// Joins arguments with `,` (no space; Java call items).
pub fn print_args(ctx: &PrintCtx, writer: &mut GraphTextWriter, args: &[ExprRef]) {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            writer.append(",");
        }
        print_expr(ctx, writer, arg);
    }
}

fn print_comma_items(ctx: &PrintCtx, writer: &mut GraphTextWriter, expr: &ExprRef, parens: bool) {
    if let ExprKind::Comma(items) = &expr.kind {
        if items.is_empty() {
            return;
        }
        if parens {
            writer.append("(");
        }
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                writer.append(",");
            }
            print_expr(ctx, writer, item);
        }
        if parens {
            writer.append(")");
        }
    }
}

fn print_expr_inner(ctx: &PrintCtx, writer: &mut GraphTextWriter, expr: &ExprRef) {
    match &expr.kind {
        ExprKind::Lit(lit) => print_lit(writer, lit),
        ExprKind::Local { reg, computed, .. } => {
            if let Some(c) = computed
                && is_filter_opaque(c)
            {
                print_expr(ctx, writer, c);
                return;
            }
            writer.append(&ctx.reg_name(*reg));
        }
        ExprKind::This { display, .. } => {
            writer.append(display);
        }
        ExprKind::Global => {
            writer.append("global");
        }
        ExprKind::GetLex { display, .. } => {
            writer.append(display);
        }
        ExprKind::Slot { display, .. } => {
            writer.append(display);
        }
        ExprKind::Member {
            base,
            display,
            dot,
            null_cond,
            ..
        } => {
            if let Some(base) = base {
                print_base(ctx, writer, base);
                if *dot {
                    writer.append(if *null_cond { "?." } else { "." });
                }
            }
            writer.append(display);
        }
        ExprKind::Index { base, index } => {
            print_base(ctx, writer, base);
            writer.append("[");
            print_expr(ctx, writer, index);
            writer.append("]");
        }
        ExprKind::Binary {
            op, left, right, ..
        } => print_binary(ctx, writer, *op, left, right),
        ExprKind::Unary { op, operand, .. } => print_unary(ctx, writer, *op, operand),
        ExprKind::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            print_expr(ctx, writer, target);
            print_assign_tail(
                ctx,
                writer,
                value.as_ref(),
                compound.as_deref(),
                ty.as_ref(),
                true,
            );
        }
        ExprKind::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => {
            writer.append(&ctx.reg_name(*reg));
            if !*hide_value {
                if let Some(op) = compound_op {
                    writer.append(" ");
                    writer.append(op);
                    writer.append("= ");
                    if let Some(v) = compound_value {
                        print_expr(ctx, writer, v);
                    }
                } else {
                    writer.append(" = ");
                    if let Some(v) = value {
                        print_set_value(ctx, writer, v, ty.as_ref());
                    }
                }
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            print_ternar(ctx, writer, cond, then_, else_)
        }
        ExprKind::Comma(_) => print_comma_items(ctx, writer, expr, true),
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => {
            let display = display_convert(ty.as_str(), value, true, *display_downcast);
            if display {
                writer.append(ty.as_str());
                writer.append("(");
                print_expr(ctx, writer, value);
                writer.append(")");
            } else {
                print_expr(ctx, writer, value);
            }
        }
        ExprKind::Convert { value, ty } => {
            let display = display_convert(ty.as_str(), value, false, false);
            if display {
                writer.append(ty.as_str());
                writer.append("(");
                print_expr(ctx, writer, value);
                writer.append(")");
            } else {
                print_expr(ctx, writer, value);
            }
        }
        ExprKind::ArrayLit(values) => {
            writer.append("[");
            print_args(ctx, writer, values);
            writer.append("]");
        }
        ExprKind::ObjectLit(pairs) => print_object(ctx, writer, pairs),
        ExprKind::FunctionRef { display } => {
            writer.append(display);
        }
        ExprKind::Temp {
            index,
            value,
            dup_src,
            dup,
        } => print_temp(ctx, writer, *index, value.as_ref(), *dup_src, *dup),
        ExprKind::GetVariable { name, .. } => print_expr(ctx, writer, name),
        ExprKind::Default => {
            writer.append("default");
        }
        ExprKind::Empty => {}
        ExprKind::Opaque { rendered, .. } => {
            writer.append(rendered);
        }
        ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::New { .. }
        | ExprKind::GetDefByName { .. }
        | ExprKind::SuperMember { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::NameExpr { .. }
        | ExprKind::FindProperty { .. }
        | ExprKind::Delete { .. }
        | ExprKind::ApplyType { .. }
        | ExprKind::Descendants { .. }
        | ExprKind::Next { .. }
        | ExprKind::HasNext { .. }
        | ExprKind::CheckFilter { .. } => print_call_family(ctx, writer, expr),
    }
}

fn is_filter_opaque(expr: &ExprRef) -> bool {
    matches!(&expr.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "FilterAvm2Item")
}
