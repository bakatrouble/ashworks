// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal lowering: IR `Lit` values to spanless AS2 expressions.

use ash_ast::as2::ast::{ConstantKind, Expr, ExprKind, FloatLit, IntLit};
use ash_ast::as2::span::Span;

use crate::graph::ecma::number_to_string;
use crate::graph::ir::Lit;
use crate::graph::item_tokens::float_literal;
use ash_ast::as2::span::Spanned;

fn constant(kind: ConstantKind) -> Expr {
    Spanned::new(Span::default(), ExprKind::Constant(kind))
}

/// One literal as a spanless AS2 expression. The AS2 AST has no
/// bool/null/undefined constant kinds: those spellings lower to
/// identifier constants, which print verbatim.
#[must_use]
pub fn lit_expr(lit: &Lit) -> Expr {
    match lit {
        Lit::Null => Expr::ident("null"),
        Lit::Undefined => Expr::ident("undefined"),
        Lit::Bool(value) => Expr::ident(if *value { "true" } else { "false" }),
        Lit::Int(value, display, _) => constant(ConstantKind::Integer(IntLit::with_raw(
            *value,
            display.to_string(),
        ))),
        Lit::Number(value) => constant(ConstantKind::Float(FloatLit::with_raw(
            *value,
            number_to_string(*value),
        ))),
        Lit::Float(value) => constant(ConstantKind::Float(FloatLit::with_raw(
            f64::from(*value),
            float_literal(f64::from(*value)),
        ))),
        Lit::Decimal(text) => Expr::ident(text.to_string()),
        Lit::Str(text) => Expr::string(text.to_string()),
        Lit::NaN | Lit::DecimalNaN => Expr::ident("NaN"),
        Lit::Float4(values) => Expr::call(
            Expr::ident("float4"),
            values
                .iter()
                .map(|part| {
                    constant(ConstantKind::Float(FloatLit::with_raw(
                        f64::from(*part),
                        float_literal(f64::from(*part)),
                    )))
                })
                .collect(),
        ),
    }
}
