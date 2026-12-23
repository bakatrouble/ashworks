// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal extraction helpers (Java
//! `As2ComponentConverter.literal` /
//! `parameterValue` / `emptyArray`).
//! Step-7 flip onto IR expressions.

use crate::xfl::component_definition::ComponentParameter;
use ffdec_graph::eval_value::EcmaValue;
use ffdec_graph::ir::{ExprKind, ExprRef, Lit};

/// Literal string form of an expression (Java
/// `literal` over direct-value items).
#[must_use]
pub fn literal_expr(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
        ExprKind::Lit(Lit::Bool(value)) => Some(value.to_string()),
        ExprKind::Lit(Lit::Int(value, ..)) => {
            Some(EcmaValue::Number(f64::from(*value)).to_string_value())
        }
        ExprKind::Lit(Lit::Number(number)) => Some(EcmaValue::Number(*number).to_string_value()),
        ExprKind::Lit(Lit::Float(value)) => {
            Some(EcmaValue::Number(f64::from(*value)).to_string_value())
        }
        _ => None,
    }
}

/// Parameter value string (Java `parameterValue`).
#[must_use]
pub fn parameter_value_expr(expr: &ExprRef, parameter: &ComponentParameter) -> Option<String> {
    if parameter.parameter_type == "Array" && empty_array_expr(expr) {
        return Some(String::new());
    }
    if parameter.parameter_type == "Array"
        && let ExprKind::ArrayLit(values) = &expr.kind
    {
        let mut out = Vec::new();
        for child in values {
            let value = literal_expr(child)?;
            // Keep complex/ambiguous arrays as
            // ActionScript rather than flattening
            // values which the Inspector cannot
            // round-trip (Java rationale).
            if value.contains(',') || value.contains('\n') || value.contains('\r') {
                return None;
            }
            out.push(value);
        }
        return Some(out.join(","));
    }
    literal_expr(expr)
}

/// Whether the expression is `new Array()` (Java
/// `emptyArray`).
#[must_use]
pub fn empty_array_expr(expr: &ExprRef) -> bool {
    let ExprKind::New { callee, args } = &expr.kind else {
        return false;
    };
    args.is_empty()
        && match &callee.kind {
            ExprKind::NameExpr { text, .. } => text.eq_ignore_ascii_case("Array"),
            _ => false,
        }
}

/// Name-field text of an expression (Java
/// `literal` over DirectValue name items, which
/// convert to name expressions in name positions).
#[must_use]
pub fn literal_name_expr(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::NameExpr { text, .. } => Some(text.to_string()),
        _ => literal_expr(expr),
    }
}
