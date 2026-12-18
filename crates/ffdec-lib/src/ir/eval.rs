// SPDX-License-Identifier: LGPL-3.0-or-later
//! Evaluation pass (Java `getResult`/`isCompileTime`,
//! FLEX-275 §2A). Quirks ported verbatim: divide-by-zero
//! sign rule (`DivideAvm2Item.java`), bundled-call null-arg
//! -> `Bool(false)` and `parseInt` radix bug
//! (`CallAVM2Item.java:175-195,:64-150`), bitwise ops via
//! `as i64` truncation, `Convert` String arm never null.
//!
//! `is_compile_time` is a distinct predicate from
//! `eval_const().is_some()` (Call: name-gated bundled
//! callees only; If-shaped nodes: condition only — here
//! Member: simple base or empty array/object literal).

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::ecma::{ecma_compare, ecma_equals, ecma_type_of};

use super::ops::{BinOp, UnOp};

pub use super::eval_time::{is_compile_time, is_converted_compile_time};
use super::{Expr, ExprKind, ExprRef, Lit};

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

/// Memoising evaluation context keyed by `Rc` identity
/// (sharing is real in the IR; Java re-evaluates).
#[derive(Debug, Default)]
pub struct EvalCtx {
    cache: HashMap<*const Expr, Option<EcmaValue>>,
}

impl EvalCtx {
    /// Creates an empty context.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

/// Static evaluation (Java `getResult`).
pub fn eval_const(expr: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    let key = std::ptr::from_ref(expr.as_ref());
    if let Some(hit) = ctx.cache.get(&key) {
        return hit.clone();
    }
    let result = eval_uncached(expr, ctx);
    ctx.cache.insert(key, result.clone());
    result
}

fn eval_uncached(expr: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    match &expr.kind {
        ExprKind::Lit(lit) => match lit {
            Lit::Null => Some(EcmaValue::Null),
            Lit::Undefined => Some(EcmaValue::Undefined),
            Lit::Bool(b) => Some(EcmaValue::Bool(*b)),
            Lit::Int(v, _) => Some(EcmaValue::Number(f64::from(*v))),
            Lit::Number(v) => Some(EcmaValue::Number(*v)),
            Lit::Float(v) => Some(EcmaValue::Number(f64::from(*v))),
            // Decimal128 payload is not carried in S1
            // (rendered text only): eval declines where
            // Java returns the Decimal object.
            Lit::Decimal(_) | Lit::DecimalNaN => None,
            Lit::Str(s) => Some(EcmaValue::Str(s.to_string())),
            // NanAvm2Item/DNanAvm2Item have no getResult.
            Lit::NaN => None,
            Lit::Float4(values) => Some(EcmaValue::Float4(
                crate::flash::abc::types::float4::Float4 { values: *values },
            )),
        },
        ExprKind::Local { computed, .. } => computed.as_ref().and_then(|c| eval_const(c, ctx)),
        ExprKind::This {
            class_last,
            basic_object,
            ..
        } => {
            if *basic_object {
                let last = class_last.as_deref().unwrap_or("Object");
                Some(EcmaValue::Object(
                    crate::flash::ecma::object_type::ObjectType::cached_this_object(last),
                ))
            } else {
                None
            }
        }
        ExprKind::Global => Some(EcmaValue::Object(
            crate::flash::ecma::object_type::ObjectType::cached_empty_display("global"),
        )),
        ExprKind::Member {
            base, eval_name, ..
        } => {
            let object_result = base.as_ref().and_then(|b| eval_const(b, ctx));
            let ecma_type = ecma_type_of(object_result.as_ref());
            if ecma_type != crate::flash::ecma::EcmaType::Object {
                if let Some(name) = eval_name {
                    return ecma_type.get_property(object_result.as_ref(), name);
                }
            }
            match base.as_ref().map(|b| &b.kind) {
                Some(ExprKind::ArrayLit(values)) if values.is_empty() => Some(EcmaValue::Undefined),
                Some(ExprKind::ObjectLit(pairs)) if pairs.is_empty() => Some(EcmaValue::Undefined),
                _ => None,
            }
        }
        ExprKind::Index { base, .. } => match &base.kind {
            ExprKind::ArrayLit(values) if values.is_empty() => Some(EcmaValue::Undefined),
            ExprKind::ObjectLit(pairs) if pairs.is_empty() => Some(EcmaValue::Undefined),
            _ => None,
        },
        ExprKind::Call { callee, args } => {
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
        ExprKind::Binary {
            op, left, right, ..
        } => eval_binary(*op, left, right, ctx),
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
            ..
        } => Some(EcmaValue::Bool(!result_as_boolean(operand, ctx))),
        ExprKind::Unary { op, operand, .. } => {
            let value = eval_const(operand, ctx)?;
            Some(match op {
                UnOp::Neg => EcmaValue::Number(-value.to_number()),
                UnOp::Plus => EcmaValue::Number(value.to_number()),
                UnOp::BitNot => EcmaValue::Number(!(value.to_number() as i64) as f64),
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
        ExprKind::ArrayLit(values) => {
            let mut out = Vec::with_capacity(values.len());
            for v in values {
                out.push(eval_const(v, ctx)?);
            }
            Some(EcmaValue::Array(Rc::new(
                crate::flash::ecma::array_type::ArrayType::new(out),
            )))
        }
        ExprKind::ObjectLit(pairs) => {
            let mut attributes = HashMap::new();
            for pair in pairs {
                let key = eval_const(&pair.name, ctx)
                    .map_or_else(|| "null".to_string(), |v| v.to_string_value());
                let value = eval_const(&pair.value, ctx).unwrap_or(EcmaValue::Null);
                attributes.insert(key, value);
            }
            Some(EcmaValue::Object(Rc::new(
                crate::flash::ecma::object_type::ObjectType::new(attributes),
            )))
        }
        ExprKind::Coerce { value, ty, .. } => {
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
        ExprKind::Convert { value, ty } => {
            let result = eval_const(value, ctx);
            match ty.as_str() {
                "Boolean" => result.map(|r| EcmaValue::Bool(r.to_boolean())),
                "Number" => result.map(|r| EcmaValue::Number(r.to_number())),
                "int" => result.map(|r| EcmaValue::Number(f64::from(r.to_int32()))),
                "uint" => {
                    #[allow(clippy::cast_precision_loss, reason = "u32 exact in f64")]
                    let converted = result.map(|r| f64::from(r.to_int32().cast_unsigned()));
                    converted.map(EcmaValue::Number)
                }
                // Java: getResultAsString (never null).
                "String" => Some(EcmaValue::Str(result_as_string(value, ctx))),
                "Object" => result,
                _ => None,
            }
        }
        ExprKind::GetVariable { computed, .. } => {
            computed.as_ref().and_then(|c| eval_const(c, ctx))
        }
        ExprKind::Temp { value, .. } => value.as_ref().and_then(|v| eval_const(v, ctx)),
        _ => None,
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "i64 shift results via Java (long) cast"
)]
fn eval_binary(op: BinOp, left: &ExprRef, right: &ExprRef, ctx: &mut EvalCtx) -> Option<EcmaValue> {
    // And/Or/In/As/Is/InstanceOf/NullCoalesce have no
    // getResult override upstream (trait default null).
    match op {
        BinOp::And
        | BinOp::Or
        | BinOp::In
        | BinOp::As
        | BinOp::Is
        | BinOp::InstanceOf
        | BinOp::NullCoalesce
        | BinOp::StringAdd => {
            if op != BinOp::StringAdd {
                return None;
            }
            // AS2 StringAddActionItem: no getResult
            // override found in-tree; keep null here and
            // let the eval harness flag any body proving
            // otherwise (AS2 bodies are not in SDT).
            return None;
        }
        _ => {}
    }
    let left_v = eval_const(left, ctx)?;
    let right_v = eval_const(right, ctx)?;
    let num = |v: &EcmaValue| v.to_number();
    Some(match op {
        BinOp::Add => {
            let l = crate::flash::ecma::ecma_script::to_primitive(&left_v, "");
            let r = crate::flash::ecma::ecma_script::to_primitive(&right_v, "");
            if matches!(l, EcmaValue::Str(_)) || matches!(r, EcmaValue::Str(_)) {
                EcmaValue::Str(format!("{}{}", l.to_string_value(), r.to_string_value()))
            } else {
                EcmaValue::Number(
                    crate::flash::ecma::ecma_script::to_number(&l)
                        + crate::flash::ecma::ecma_script::to_number(&r),
                )
            }
        }
        BinOp::Sub => EcmaValue::Number(num(&left_v) - num(&right_v)),
        BinOp::Mul => EcmaValue::Number(num(&left_v) * num(&right_v)),
        BinOp::Div => {
            let l = num(&left_v);
            let r = num(&right_v);
            EcmaValue::Number(if r == 0.0 {
                if l < 0.0 {
                    f64::NEG_INFINITY
                } else if l > 0.0 {
                    f64::INFINITY
                } else {
                    f64::NAN
                }
            } else {
                l / r
            })
        }
        BinOp::Mod => {
            let r = num(&right_v);
            if r.is_nan() || r == 0.0 {
                EcmaValue::Number(f64::NAN)
            } else {
                EcmaValue::Number((num(&left_v) as i64).wrapping_rem(r as i64) as f64)
            }
        }
        BinOp::LShift => EcmaValue::Number(f64::from(
            (left_v.to_number() as i32).wrapping_shl(right_v.to_number() as u32),
        )),
        BinOp::RShift => EcmaValue::Number(
            (left_v.to_number() as i64).wrapping_shr(right_v.to_number() as u32) as f64,
        ),
        BinOp::URShift => EcmaValue::Number(
            ((left_v.to_number() as i64) as u64).wrapping_shr(right_v.to_number() as u32) as i64
                as f64,
        ),
        BinOp::BitAnd => {
            EcmaValue::Number(((left_v.to_number() as i64) & (right_v.to_number() as i64)) as f64)
        }
        BinOp::BitOr => {
            EcmaValue::Number(((left_v.to_number() as i64) | (right_v.to_number() as i64)) as f64)
        }
        BinOp::BitXor => {
            EcmaValue::Number(((left_v.to_number() as i64) ^ (right_v.to_number() as i64)) as f64)
        }
        BinOp::Eq => EcmaValue::Bool(ecma_equals(&left_v, &right_v)),
        BinOp::Neq => EcmaValue::Bool(!ecma_equals(&left_v, &right_v)),
        BinOp::StrictEq => EcmaValue::Bool(
            std::mem::discriminant(&left_v) == std::mem::discriminant(&right_v)
                && ecma_equals(&left_v, &right_v),
        ),
        BinOp::StrictNeq => EcmaValue::Bool(
            std::mem::discriminant(&left_v) != std::mem::discriminant(&right_v)
                || !ecma_equals(&left_v, &right_v),
        ),
        BinOp::Lt => match ecma_compare(&left_v, &right_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c == -1),
        },
        BinOp::Le => match ecma_compare(&right_v, &left_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c != -1),
        },
        BinOp::Gt => match ecma_compare(&right_v, &left_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c == -1),
        },
        BinOp::Ge => match ecma_compare(&left_v, &right_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c != -1),
        },
        BinOp::StringAdd
        | BinOp::And
        | BinOp::Or
        | BinOp::NullCoalesce
        | BinOp::In
        | BinOp::InstanceOf
        | BinOp::As
        | BinOp::Is => unreachable!("declined above"),
    })
}

/// Java `getResultAsBoolean` (GraphTargetItem.java:760).
pub fn result_as_boolean(expr: &ExprRef, ctx: &mut EvalCtx) -> bool {
    // ThisAVM2Item.getResultAsBoolean is constant true.
    if matches!(expr.kind, ExprKind::This { .. }) {
        return true;
    }
    eval_const(expr, ctx).is_some_and(|v| v.to_boolean())
}

/// Java `getResultAsString` (never null; `"null"` fallback).
pub fn result_as_string(expr: &ExprRef, ctx: &mut EvalCtx) -> String {
    eval_const(expr, ctx).map_or_else(|| "null".to_string(), |v| v.to_string_value())
}

/// Java `bundledFunctions` dispatch (CallAVM2Item.java
/// :64-150); `parseInt` radix reads `args[0]` again when a
/// second argument is present (:70-72), preserved verbatim.
fn bundled_call(name: &str, args: &[EcmaValue]) -> Option<EcmaValue> {
    use crate::flash::ecma::ecma_script as es;
    use crate::flash::ecma::ecma_script_uri as uri;
    let first = args.first()?;
    let result = match name {
        "parseInt" => {
            let zero = EcmaValue::Number(0.0);
            let radix = if args.len() > 1 { &args[0] } else { &zero };
            es::parse_int(first, radix)
        }
        "parseFloat" => EcmaValue::Number(es::parse_float(first)),
        "Number" => EcmaValue::Number(es::to_number(first)),
        "isNaN" => EcmaValue::Bool(es::is_nan(first)),
        "int" => EcmaValue::Number(f64::from(es::to_int32(first))),
        "uint" => EcmaValue::Number(f64::from(es::to_uint32(first))),
        "encodeURI" => EcmaValue::Str(uri::encode_uri(first)),
        "decodeURI" => EcmaValue::Str(uri::decode_uri(first)),
        "encodeURIComponent" => EcmaValue::Str(uri::encode_uri_component(first)),
        "decodeURIComponent" => EcmaValue::Str(uri::decode_uri_component(first)),
        "escape" => EcmaValue::Str(uri::escape(first)),
        "unescape" => EcmaValue::Str(uri::unescape(first)),
        _ => return None,
    };
    Some(result)
}
