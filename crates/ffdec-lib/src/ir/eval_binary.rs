// SPDX-License-Identifier: LGPL-3.0-or-later
//! Binary evaluation arms (split of `ir::eval` for the
//! layout limit).

use crate::flash::EcmaValue;
use crate::flash::ecma::{ecma_compare, ecma_equals};

use super::ExprRef;
use super::eval::eval_const;
use super::eval_ctx::EvalCtx;
use super::ops::BinOp;
use crate::flash::ecma::ecma_script::{to_number, to_primitive};
use crate::numconv::count_f64_i64;
use crate::numconv::sat_i32;
use crate::numconv::sat_i64;

/// Comparison arm group of [`eval_binary`].
pub(super) fn eval_compare(op: BinOp, left_v: &EcmaValue, right_v: &EcmaValue) -> EcmaValue {
    match op {
        BinOp::Eq => EcmaValue::Bool(ecma_equals(left_v, right_v)),
        BinOp::Neq => EcmaValue::Bool(!ecma_equals(left_v, right_v)),
        BinOp::StrictEq => EcmaValue::Bool(
            std::mem::discriminant(left_v) == std::mem::discriminant(right_v)
                && ecma_equals(left_v, right_v),
        ),
        BinOp::StrictNeq => EcmaValue::Bool(
            std::mem::discriminant(left_v) != std::mem::discriminant(right_v)
                || !ecma_equals(left_v, right_v),
        ),
        BinOp::Lt => match ecma_compare(left_v, right_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c == -1),
        },
        BinOp::Le => match ecma_compare(right_v, left_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c != -1),
        },
        BinOp::Gt => match ecma_compare(right_v, left_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c == -1),
        },
        BinOp::Ge => match ecma_compare(left_v, right_v) {
            None => EcmaValue::Undefined,
            Some(c) => EcmaValue::Bool(c != -1),
        },
        _ => unreachable!("non-comparison op"),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "(long)/(int)/(uint) cast semantics intentional (bitwise/shift ops)"
)]
pub(super) fn eval_binary(
    op: BinOp,
    left: &ExprRef,
    right: &ExprRef,
    ctx: &mut EvalCtx,
) -> Option<EcmaValue> {
    // And/Or/In/As/Is/InstanceOf/NullCoalesce: no getResult upstream.
    match op {
        BinOp::And
        | BinOp::Or
        | BinOp::As2And
        | BinOp::As2Or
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
            // otherwise (AS2 bodies are not in the sample SWF).
            return None;
        }
        _ => {}
    }
    let left_v = eval_const(left, ctx)?;
    let right_v = eval_const(right, ctx)?;
    let num = |v: &EcmaValue| v.to_number();
    Some(match op {
        BinOp::Add => {
            let l = to_primitive(&left_v, "");
            let r = to_primitive(&right_v, "");
            if matches!(l, EcmaValue::Str(_)) || matches!(r, EcmaValue::Str(_)) {
                EcmaValue::Str(format!("{}{}", l.to_string_value(), r.to_string_value()))
            } else {
                EcmaValue::Number(to_number(&l) + to_number(&r))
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
                EcmaValue::Number(count_f64_i64(
                    (sat_i64(num(&left_v))).wrapping_rem(sat_i64(r)),
                ))
            }
        }
        BinOp::LShift => EcmaValue::Number(f64::from(
            (sat_i32(left_v.to_number())).wrapping_shl(right_v.to_number() as u32),
        )),
        BinOp::RShift => EcmaValue::Number(count_f64_i64(
            (sat_i64(left_v.to_number())).wrapping_shr(right_v.to_number() as u32),
        )),
        BinOp::URShift => EcmaValue::Number(count_f64_i64(
            ((sat_i64(left_v.to_number())) as u64).wrapping_shr(right_v.to_number() as u32) as i64,
        )),
        BinOp::BitAnd => EcmaValue::Number(count_f64_i64(
            (sat_i64(left_v.to_number())) & (sat_i64(right_v.to_number())),
        )),
        BinOp::BitOr => EcmaValue::Number(count_f64_i64(
            (sat_i64(left_v.to_number())) | (sat_i64(right_v.to_number())),
        )),
        BinOp::BitXor => EcmaValue::Number(count_f64_i64(
            (sat_i64(left_v.to_number())) ^ (sat_i64(right_v.to_number())),
        )),
        BinOp::Eq
        | BinOp::Neq
        | BinOp::StrictEq
        | BinOp::StrictNeq
        | BinOp::Lt
        | BinOp::Le
        | BinOp::Gt
        | BinOp::Ge => eval_compare(op, &left_v, &right_v),
        BinOp::StringAdd
        | BinOp::And
        | BinOp::Or
        | BinOp::As2And
        | BinOp::As2Or
        | BinOp::NullCoalesce
        | BinOp::In
        | BinOp::InstanceOf
        | BinOp::As
        | BinOp::Is => unreachable!("declined above"),
    })
}
