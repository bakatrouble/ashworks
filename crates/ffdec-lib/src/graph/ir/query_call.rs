// SPDX-License-Identifier: LGPL-3.0-or-later
//! Call-shape and constant-value helpers over IR
//! expressions (split of `query.rs` for the layout
//! gate; re-exported as `crate::graph::ir::query::*`).

use crate::graph::eval_value::EcmaValue;

use super::{ExprKind, ExprRef};

/// Call parts of an expression: `(receiver, name, args)`
/// for method-call forms (`CallMethod`, and `Call` over a
/// member callee). The receiver is the callee itself for
/// empty-base (findproperty) calls.
#[must_use]
pub fn call_parts(expr: &ExprRef) -> Option<(&ExprRef, Option<String>, &[ExprRef])> {
    match &expr.kind {
        ExprKind::CallMethod {
            receiver,
            method,
            args,
        } => Some((receiver, Some(method.to_string()), args)),
        ExprKind::Call { callee, args, .. } => match &callee.kind {
            ExprKind::Member {
                base,
                eval_name,
                name,
                ..
            } => {
                let receiver = base.as_ref().unwrap_or(callee);
                let resolved = match eval_name {
                    Some(n) => Some(n.to_string()),
                    None => name.as_ref().and_then(|n| match &n.kind {
                        ExprKind::Lit(crate::graph::ir::Lit::Str(s)) => Some(s.to_string()),
                        _ => None,
                    }),
                };
                Some((receiver, resolved, args))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Constant ECMA value of a literal (post-coerce)
/// expression (Java `getResult` over value items).
#[must_use]
pub fn const_ecma_value(expr: &ExprRef) -> Option<EcmaValue> {
    match &expr.kind {
        ExprKind::Lit(lit) => Some(match lit {
            crate::graph::ir::Lit::Null => EcmaValue::Null,
            crate::graph::ir::Lit::Undefined => EcmaValue::Undefined,
            crate::graph::ir::Lit::Bool(b) => EcmaValue::Bool(*b),
            crate::graph::ir::Lit::Int(i, _, _) => EcmaValue::Number(f64::from(*i)),
            crate::graph::ir::Lit::Number(n) => EcmaValue::Number(*n),
            crate::graph::ir::Lit::Float(f) => EcmaValue::Number(f64::from(*f)),
            crate::graph::ir::Lit::Decimal(text) => EcmaValue::Number(text.parse().ok()?),
            crate::graph::ir::Lit::Str(s) => EcmaValue::Str(s.to_string()),
            crate::graph::ir::Lit::NaN | crate::graph::ir::Lit::DecimalNaN => {
                EcmaValue::Number(f64::NAN)
            }
            crate::graph::ir::Lit::Float4(_) => return None,
        }),
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => const_ecma_value(value),
        _ => None,
    }
}
