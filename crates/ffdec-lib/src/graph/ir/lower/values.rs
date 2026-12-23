// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal lowering: IR `Lit` values to spanless asc expressions.

use ash_ast::as3::ast::{Expr, ExprKind};
use ash_ids::Symbol;

use crate::graph::ecma::number_to_string;
use crate::graph::ir::Lit;
use crate::graph::item_tokens::float_literal;

/// One literal as a spanless asc expression.
#[must_use]
pub fn lit_expr(lit: &Lit) -> Expr {
    let kind = match lit {
        Lit::Null => ExprKind::Null,
        Lit::Undefined => ExprKind::Undefined,
        Lit::Bool(value) => ExprKind::Bool(*value),
        Lit::Int(_, display, _) => ExprKind::Number(display.to_string()),
        Lit::Number(value) => ExprKind::Number(number_to_string(*value)),
        Lit::Float(value) => ExprKind::Number(float_literal(f64::from(*value))),
        Lit::Decimal(text) => ExprKind::Decimal(text.to_string()),
        Lit::Str(text) => ExprKind::Str(text.to_string()),
        Lit::NaN => ExprKind::NaN,
        Lit::DecimalNaN => ExprKind::DecimalNaN,
        Lit::Float4(values) => ExprKind::Call {
            callee: Box::new(Expr::spanless(ExprKind::Ident(Symbol::intern("float4")))),
            args: values
                .iter()
                .map(|part| Expr::spanless(ExprKind::Number(float_literal(f64::from(*part)))))
                .collect(),
        },
    };
    Expr::spanless(kind)
}
