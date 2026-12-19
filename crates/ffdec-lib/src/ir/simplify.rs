// SPDX-License-Identifier: LGPL-3.0-or-later
//! Simplification pass (Java `simplify`/`simplifySomething`,
//! `graph_target_item/simplify.rs`): binary/unary operands
//! recurse with their Java coerces; compile-time roots fold
//! through `eval` + the implicit coerce to a literal.
//! Unlike the old trait default (clone-then-fold, no child
//! recursion for most types), the IR pass recurses the
//! families Java recursed (`BinaryOpItemBase.simplify`,
//! `UnaryOpItemBase.simplify`) and folds roots — the
//! conservative superset, proven by the eval harness.

use std::rc::Rc;

use crate::flash::EcmaValue;

use super::eval::{self, EvalCtx};
use super::query;
use super::{Expr, ExprKind, ExprRef, Lit};

/// Java `valToItem` (AVM2 dialect) as an IR literal.
#[must_use]
pub fn lit_from_value(value: &EcmaValue) -> Option<ExprRef> {
    match value {
        EcmaValue::Bool(b) => Some(Expr::new(ExprKind::Lit(Lit::Bool(*b)))),
        EcmaValue::Undefined => Some(Expr::new(ExprKind::Lit(Lit::Undefined))),
        EcmaValue::Null => Some(Expr::new(ExprKind::Lit(Lit::Null))),
        EcmaValue::Number(number) => {
            if number.fract() == 0.0
                && *number >= f64::from(i32::MIN)
                && *number <= f64::from(i32::MAX)
            {
                #[expect(clippy::cast_possible_truncation, reason = "range-checked above")]
                let int = *number as i32;
                let int_item = crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item::new(None, None, int);
                let mut writer = crate::flash::helpers::graph_text_writer::GraphTextWriter::new();
                crate::graph::graph_target_item::GraphTargetItem::append_to(
                    &int_item,
                    &mut writer,
                    &crate::graph::model::local_data::LocalData::new(),
                );
                let formatted = writer.as_str().to_string();
                let multiplicative =
                    crate::graph::graph_target_item::GraphTargetItem::get_precedence(&int_item)
                        == crate::graph::graph_target_item::PRECEDENCE_MULTIPLICATIVE;
                Some(Expr::new(ExprKind::Lit(Lit::Int(
                    int,
                    Rc::from(formatted.as_str()),
                    multiplicative,
                ))))
            } else {
                Some(Expr::new(ExprKind::Lit(Lit::Number(*number))))
            }
        }
        EcmaValue::Str(text) => Some(Expr::new(ExprKind::Lit(Lit::Str(Rc::from(text.as_str()))))),
        EcmaValue::Array(array) => Some(Expr::new(ExprKind::ArrayLit(
            array.values().iter().filter_map(lit_from_value).collect(),
        ))),
        EcmaValue::Object(attrs) => Some(Expr::new(ExprKind::ObjectLit(
            attrs
                .get_attribute_names()
                .map(|k| super::ObjectPair {
                    name: Expr::new(ExprKind::Lit(Lit::Str(Rc::from(k.as_str())))),
                    name_paren: false,
                    value: lit_from_value(&attrs.get_attribute(k))
                        .unwrap_or_else(|| Expr::new(ExprKind::Empty)),
                })
                .collect(),
        ))),
        EcmaValue::Float4(f4) => Some(Expr::new(ExprKind::Lit(Lit::Float4(f4.values)))),
        EcmaValue::Decimal(_) | EcmaValue::NotCompileTime(_) => None,
    }
}

/// Simplify under an implicit coerce (Java `simplify(String)`).
pub fn simplify(expr: &ExprRef, implicit_coerce: &str, ctx: &mut EvalCtx) -> ExprRef {
    if query::is_simple(expr) && implicit_coerce.is_empty() {
        return expr.clone();
    }
    let rebuilt = rebuild(expr, ctx);
    fold_root(&rebuilt, implicit_coerce, ctx)
}

fn fold_root(expr: &ExprRef, implicit_coerce: &str, ctx: &mut EvalCtx) -> ExprRef {
    let compile = eval::is_compile_time(expr);
    let converted_ok = !implicit_coerce.is_empty() && eval::is_converted_compile_time(expr);
    if !compile && !converted_ok {
        return expr.clone();
    }
    let Some(result) = eval::eval_const(expr, ctx) else {
        return expr.clone();
    };
    let converted = match implicit_coerce {
        "String" => EcmaValue::Str(result.to_string_value()),
        "Number" => EcmaValue::Number(result.to_number()),
        "int" => EcmaValue::Number(f64::from(result.to_int32())),
        "Boolean" => EcmaValue::Bool(result.to_boolean()),
        _ => result,
    };
    lit_from_value(&converted).unwrap_or_else(|| expr.clone())
}

/// Recurse the Java-recursive families with operand coerces.
fn rebuild(expr: &ExprRef, ctx: &mut EvalCtx) -> ExprRef {
    match &expr.kind {
        ExprKind::Binary {
            op,
            left,
            right,
            coerce_left,
            coerce_right,
        } => Expr::at(
            ExprKind::Binary {
                op: *op,
                left: simplify(left, coerce_left.as_deref().unwrap_or(""), ctx),
                right: simplify(right, coerce_right.as_deref().unwrap_or(""), ctx),
                coerce_left: coerce_left.clone(),
                coerce_right: coerce_right.clone(),
            },
            expr.line,
        ),
        ExprKind::Unary { op, operand, ty } => Expr::at(
            ExprKind::Unary {
                op: *op,
                operand: simplify(operand, "", ctx),
                ty: ty.clone(),
            },
            expr.line,
        ),
        ExprKind::Coerce {
            value,
            ty,
            display_downcast,
        } => Expr::at(
            ExprKind::Coerce {
                value: simplify(value, "", ctx),
                ty: ty.clone(),
                display_downcast: *display_downcast,
            },
            expr.line,
        ),
        ExprKind::Convert { value, ty } => Expr::at(
            ExprKind::Convert {
                value: simplify(value, "", ctx),
                ty: ty.clone(),
            },
            expr.line,
        ),
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => Expr::at(
            ExprKind::Call {
                callee: simplify(callee, "", ctx),
                args: args.iter().map(|a| simplify(a, "", ctx)).collect(),
                receiver: receiver.as_ref().map(|r| simplify(r, "", ctx)),
            },
            expr.line,
        ),
        ExprKind::Member {
            base,
            display,
            dot,
            null_cond,
            eval_name,
            ty,
            call_type,
            name,
            namespace,
        } => Expr::at(
            ExprKind::Member {
                base: base.as_ref().map(|b| simplify(b, "", ctx)),
                display: display.clone(),
                dot: *dot,
                null_cond: *null_cond,
                eval_name: eval_name.clone(),
                ty: ty.clone(),
                call_type: call_type.clone(),
                name: name.as_ref().map(|n| simplify(n, "", ctx)),
                namespace: namespace.as_ref().map(|n| simplify(n, "", ctx)),
            },
            expr.line,
        ),
        _ => expr.clone(),
    }
}
