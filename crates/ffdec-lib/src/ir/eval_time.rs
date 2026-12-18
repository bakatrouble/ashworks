// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-time predicates (split of `eval.rs`).

use super::eval::BUNDLED_FUNCTION_NAMES;
use super::ops::UnOp;
use super::query;
use super::{Expr, ExprKind, Lit};

/// Java `isCompileTime` (distinct from eval success).
#[must_use]
pub fn is_compile_time(expr: &Expr) -> bool {
    match &expr.kind {
        // Nan/DNan items have no isCompileTime override.
        ExprKind::Lit(
            Lit::Int(..)
            | Lit::Number(_)
            | Lit::Str(_)
            | Lit::Bool(_)
            | Lit::Null
            | Lit::Undefined
            | Lit::Float(_)
            | Lit::Decimal(_)
            | Lit::Float4(_),
        ) => true,
        ExprKind::Global => false,
        ExprKind::Local { computed, .. } => computed
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ExprKind::Lit(Lit::Undefined))),
        ExprKind::Member { .. } => member_compile_time(expr),
        ExprKind::Call { callee, args } => {
            args.iter().all(|a| is_compile_time(a))
                && matches!(&callee.kind, ExprKind::GetLex { raw, .. } if BUNDLED_FUNCTION_NAMES.contains(&raw.as_ref()))
        }
        ExprKind::Binary { left, right, .. } => {
            is_converted_compile_time(left) && is_converted_compile_time(right)
        }
        ExprKind::Unary { op, operand, .. } => match op {
            UnOp::Not => is_compile_time(operand),
            _ => is_converted_compile_time(operand),
        },
        ExprKind::Coerce { value, ty, .. } => {
            matches!(
                ty.as_str(),
                "String" | "Boolean" | "int" | "uint" | "Number" | "float" | "float4"
            ) && is_converted_compile_time(value)
        }
        ExprKind::Convert { value, .. } => is_converted_compile_time(value),
        ExprKind::ArrayLit(values) => values.iter().all(|v| is_compile_time(v)),
        ExprKind::ObjectLit(pairs) => pairs
            .iter()
            .all(|p| is_compile_time(&p.name) && is_compile_time(&p.value)),
        ExprKind::Temp { value, .. } => value.as_ref().is_some_and(|v| is_compile_time(v)),
        ExprKind::Index { base, .. } => {
            matches!(&base.kind, ExprKind::ArrayLit(v) if v.is_empty())
                || matches!(&base.kind, ExprKind::ObjectLit(p) if p.is_empty())
        }
        _ => false,
    }
}

fn member_compile_time(expr: &Expr) -> bool {
    if let ExprKind::Member {
        base: Some(base), ..
    } = &expr.kind
    {
        if query::is_simple(base) {
            return true;
        }
        match &base.kind {
            ExprKind::ArrayLit(values) if values.is_empty() => return true,
            ExprKind::ObjectLit(pairs) if pairs.is_empty() => return true,
            _ => {}
        }
    }
    false
}

/// Java `isConvertedCompileTime` approximation: `this`
/// basic objects and locals computing to them convert;
/// everything else delegates to `is_compile_time` (the
/// GetProperty constructor-name branch is not modelled).
#[must_use]
pub fn is_converted_compile_time(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::This { basic_object, .. } => *basic_object,
        ExprKind::Local { computed, .. } => computed.as_ref().is_some_and(|c| {
            matches!(&c.kind, ExprKind::This { .. }) && is_converted_compile_time(c)
        }),
        _ => is_compile_time(expr),
    }
}
