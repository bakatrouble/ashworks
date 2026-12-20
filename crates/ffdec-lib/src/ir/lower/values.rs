// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal lowering: IR `Lit` values to spanless asc expressions.

use ash_asc_parser::ast::{Expr, ExprKind};
use ash_ids::Symbol;

use crate::flash::ecma::number_to_string;
use crate::ir::Lit;

/// Float literal text (Java `FloatItem` print: ECMA number text
/// plus the `f` suffix when finite; mirrors the token printer).
#[must_use]
pub fn float_text(value: f64) -> String {
    if value.is_finite() {
        format!("{}f", number_to_string(value))
    } else {
        number_to_string(value)
    }
}

/// One literal as a spanless asc expression.
#[must_use]
pub fn lit_expr(lit: &Lit) -> Expr {
    let kind = match lit {
        Lit::Null => ExprKind::Null,
        Lit::Undefined => ExprKind::Undefined,
        Lit::Bool(value) => ExprKind::Bool(*value),
        Lit::Int(_, display, _) => ExprKind::Number(display.to_string()),
        Lit::Number(value) => ExprKind::Number(number_to_string(*value)),
        Lit::Float(value) => ExprKind::Number(float_text(f64::from(*value))),
        Lit::Decimal(text) => ExprKind::Decimal(text.to_string()),
        Lit::Str(text) => ExprKind::Str(text.to_string()),
        Lit::NaN => ExprKind::NaN,
        Lit::DecimalNaN => ExprKind::DecimalNaN,
        Lit::Float4(values) => ExprKind::Call {
            callee: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("float4")))),
            args: values
                .iter()
                .map(|part| Expr::spanless(ExprKind::Number(float_text(f64::from(*part)))))
                .collect(),
        },
    };
    Expr::spanless(kind)
}
