// SPDX-License-Identifier: LGPL-3.0-or-later
//! Evaluation pass (Java `getResult`/`isCompileTime`,
//!  §2A). Quirks ported verbatim: divide-by-zero
//! sign rule (`DivideAvm2Item.java`), bundled-call null-arg
//! -> `Bool(false)` and `parseInt` radix bug
//! (`CallAVM2Item.java:175-195,:64-150`), bitwise ops via
//! `as i64` truncation, `Convert` String arm never null.
//!
//! `is_compile_time` is distinct from `eval_const().is_some()`
//! (Call is name-gated; Member needs a simple/empty base).

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::ecma::ecma_type_of;

use super::ops::UnOp;

use super::eval_binary::eval_binary;
use super::eval_time::bundled_call;
pub use super::eval_time::{
    is_compile_time, is_converted_compile_time, result_as_boolean, result_as_string,
};
use super::{ExprKind, ExprRef, Lit, TypeExpr};

/// Bundled ECMA function names (`CallAVM2Item.java`).
pub const BUNDLED_FUNCTION_NAMES: [&str; 12] = [
    "parseInt",
    "parseFloat",
    "Number",
    "isNaN",
    "int",
    "uint",
    "encodeURI",
    "decodeURI",
    "encodeURIComponent",
    "decodeURIComponent",
    "escape",
    "unescape",
];

pub use super::eval_ctx::{CACHE_CAP, EvalCtx};
use crate::flash::abc::types::float4::Float4;
use crate::flash::ecma::EcmaType;
use crate::flash::ecma::array_type::ArrayType;
use crate::flash::ecma::object_type::ObjectType;
use crate::numconv::count_f64_i64;

/// Static evaluation (Java `getResult`).
pub fn eval_const(expr: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    if let Some(hit) = ctx.lookup(expr) {
        return hit.clone();
    }
    let result = eval_uncached(expr, ctx);
    ctx.store(expr, result.as_ref());
    result
}

fn eval_uncached(expr: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    match &expr.kind {
        ExprKind::Lit(lit) => eval_lit_arm(lit),
        ExprKind::Local { computed, .. } => computed.as_ref().and_then(|c| eval_const(c, ctx)),
        ExprKind::This {
            class_last,
            basic_object,
            ..
        } => {
            if *basic_object {
                let last = class_last.as_deref().unwrap_or("Object");
                Some(EcmaValue::Object(ObjectType::cached_this_object(last)))
            } else {
                None
            }
        }
        ExprKind::Global => Some(EcmaValue::Object(ObjectType::cached_empty_display(
            "global",
        ))),
        ExprKind::Member {
            base, eval_name, ..
        } => eval_member_arm(base.as_ref(), eval_name.as_ref(), ctx),
        ExprKind::Index { base, .. } => match &base.kind {
            ExprKind::ArrayLit(values) if values.is_empty() => Some(EcmaValue::Undefined),
            ExprKind::ObjectLit(pairs) if pairs.is_empty() => Some(EcmaValue::Undefined),
            _ => None,
        },
        ExprKind::Call { callee, args, .. } => eval_call_arm(expr, callee, args, ctx),
        ExprKind::Binary {
            op, left, right, ..
        } => eval_binary(*op, left, right, ctx),
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
            ..
        } => Some(EcmaValue::Bool(!result_as_boolean(operand, ctx))),
        ExprKind::Unary { op, operand, .. } => eval_unary_arm(*op, operand, ctx),
        ExprKind::ArrayLit(values) => {
            let mut out = Vec::with_capacity(values.len());
            for v in values {
                out.push(eval_const(v, ctx)?);
            }
            Some(EcmaValue::Array(Rc::new(ArrayType::new(out))))
        }
        ExprKind::ObjectLit(pairs) => {
            let mut attributes = HashMap::new();
            for pair in pairs {
                let key = eval_const(&pair.name, ctx)
                    .map_or_else(|| "null".to_string(), |v| v.to_string_value());
                let value = eval_const(&pair.value, ctx).unwrap_or(EcmaValue::Null);
                attributes.insert(key, value);
            }
            Some(EcmaValue::Object(Rc::new(ObjectType::new(attributes))))
        }
        ExprKind::Coerce { value, ty, .. } => eval_coerce_arm(value, ty, ctx),
        ExprKind::Convert { value, ty } => eval_convert_arm(value, ty, ctx),
        ExprKind::Swap => Some(EcmaValue::Null),
        ExprKind::Pop(resolved, _) => Some(
            resolved
                .as_ref()
                .and_then(|v| eval_const(v, ctx))
                .unwrap_or(EcmaValue::Null),
        ),
        ExprKind::IncAmt {
            value,
            increment,
            integer,
            ..
        } => eval_inc_amt_arm(value, *increment, *integer, ctx),
        ExprKind::GetVariable { computed, .. } => {
            computed.as_ref().and_then(|c| eval_const(c, ctx))
        }
        ExprKind::Temp { value, .. } => value.as_ref().and_then(|v| eval_const(v, ctx)),
        _ => None,
    }
}

/// Literal arm of [`eval_uncached`].
fn eval_lit_arm(lit: &Lit) -> Option<EcmaValue> {
    match lit {
        Lit::Null => Some(EcmaValue::Null),
        Lit::Undefined => Some(EcmaValue::Undefined),
        Lit::Bool(b) => Some(EcmaValue::Bool(*b)),
        Lit::Int(v, _, _) => Some(EcmaValue::Number(f64::from(*v))),
        Lit::Number(v) => Some(EcmaValue::Number(*v)),
        Lit::Float(v) => Some(EcmaValue::Number(f64::from(*v))),
        // Decimal128 payload is not carried in S1
        // (rendered text only): eval declines where
        // Java returns the Decimal object.
        // Decimal payloads are rendered-text only in
        // S1; Nan/DNan have no getResult upstream.
        Lit::Decimal(_) | Lit::DecimalNaN | Lit::NaN => None,
        Lit::Str(s) => Some(EcmaValue::Str(s.to_string())),
        Lit::Float4(values) => Some(EcmaValue::Float4(Float4 { values: *values })),
    }
}

/// Member arm of [`eval_uncached`].
fn eval_member_arm(
    base: Option<&ExprRef>,
    eval_name: Option<&Rc<str>>,
    ctx: &mut EvalCtx,
) -> Option<EcmaValue> {
    let object_result = base.and_then(|b| eval_const(b, ctx));
    let ecma_type = ecma_type_of(object_result.as_ref());
    if ecma_type != EcmaType::Object
        && let Some(name) = eval_name
    {
        return ecma_type.get_property(object_result.as_ref(), name);
    }
    match base.map(|b| &b.kind) {
        Some(ExprKind::ArrayLit(values)) if values.is_empty() => Some(EcmaValue::Undefined),
        Some(ExprKind::ObjectLit(pairs)) if pairs.is_empty() => Some(EcmaValue::Undefined),
        _ => None,
    }
}

/// Call arm of [`eval_uncached`].
fn eval_call_arm(
    expr: &ExprRef,
    callee: &ExprRef,
    args: &[ExprRef],
    ctx: &mut EvalCtx,
) -> Option<EcmaValue> {
    // Java CallAVM2Item.getResult: compile-time
    // gate, null arg result -> Bool(false) quirk.
    if !is_compile_time(expr) {
        return None;
    }
    let mut oargs: Vec<EcmaValue> = Vec::new();
    for arg in args {
        match eval_const(arg, ctx) {
            Some(r) => oargs.push(r),
            None => return Some(EcmaValue::Bool(false)),
        }
    }
    if let ExprKind::GetLex { raw, .. } = &callee.kind {
        return bundled_call(raw, &oargs);
    }
    None
}

/// Non-`!` unary arm of [`eval_uncached`].
#[expect(
    clippy::cast_possible_truncation,
    reason = "bitnot via i64 truncation; result widened to f64"
)]
fn eval_unary_arm(op: UnOp, operand: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    let value = eval_const(operand, ctx)?;
    Some(match op {
        UnOp::Neg => EcmaValue::Number(-value.to_number()),
        UnOp::Plus => EcmaValue::Number(value.to_number()),
        UnOp::BitNot => EcmaValue::Number(count_f64_i64(!(value.to_number() as i64))),
        UnOp::TypeOf => {
            return Some(EcmaValue::Str(
                match &value {
                    EcmaValue::Undefined => "undefined",
                    EcmaValue::Bool(_) => "Boolean",
                    EcmaValue::Number(_) => "number",
                    EcmaValue::Str(_) => "string",
                    _ => "object",
                }
                .to_string(),
            ));
        }
        // Not handled above; inc/dec have no
        // getResult override upstream.
        UnOp::Not | UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec => {
            return None;
        }
    })
}

/// Coerce arm of [`eval_uncached`].
fn eval_coerce_arm(value: &ExprRef, ty: &TypeExpr, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    let result = eval_const(value, ctx)?;
    if ty.as_str() == "String" {
        match result {
            EcmaValue::Null | EcmaValue::Undefined => Some(EcmaValue::Null),
            _ => Some(EcmaValue::Str(result.to_string_value())),
        }
    } else {
        Some(result)
    }
}

/// Convert arm of [`eval_uncached`].
fn eval_convert_arm(value: &ExprRef, ty: &TypeExpr, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    let result = eval_const(value, ctx);
    match ty.as_str() {
        "Boolean" => result.map(|r| EcmaValue::Bool(r.to_boolean())),
        "Number" => result.map(|r| EcmaValue::Number(r.to_number())),
        "int" => result.map(|r| EcmaValue::Number(f64::from(r.to_int32()))),
        "uint" => {
            let converted = result.map(|r| f64::from(r.to_int32().cast_unsigned()));
            converted.map(EcmaValue::Number)
        }
        // Java: getResultAsString (never null).
        "String" => Some(EcmaValue::Str(result_as_string(value, ctx))),
        "Object" => result,
        _ => None,
    }
}

/// IncAmt arm of [`eval_uncached`].
fn eval_inc_amt_arm(
    value: &ExprRef,
    increment: bool,
    integer: bool,
    ctx: &mut EvalCtx,
) -> Option<EcmaValue> {
    let base = eval_const(value, ctx)?;
    if integer {
        let i = base.to_int32();
        let adjusted = if increment {
            i.wrapping_add(1)
        } else {
            i.wrapping_sub(1)
        };
        Some(EcmaValue::Number(f64::from(adjusted)))
    } else if increment {
        Some(EcmaValue::Number(base.to_number() + 1.0))
    } else {
        Some(EcmaValue::Number(base.to_number() - 1.0))
    }
}
