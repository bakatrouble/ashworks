//! Semantics: comparison-with-null/undefined checks
//! (`ConstantEvaluator.java:1608-1645` error plus the Lint
//! `BadNullComparision`/`BadUndefinedComparision` warnings,
//! `LintEvaluator.java:1128-1165`).

use super::argument_coercions::{is_numeric, is_value_type, printed_type};
use super::coerce_infer::unwrapped;
use super::coerce_walk::WalkState;
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use ash_asc_parser::ast::{BinOp, Expr, ExprKind};
use ash_asc_parser::diag::AscCode;

impl Resolver {
    /// Comparison with `null`/`undefined` (`ConstantEvaluator.java:
    /// 1608-1645` plus the Lint warnings at
    /// `LintEvaluator.java:1128-1165`): numeric-vs-null is the
    /// 1176 error, Boolean-vs-null and typed-vs-undefined are Lint
    /// warnings, everything else is silent.
    pub(crate) fn check_comparison_null(
        &mut self,
        file: usize,
        state: &WalkState<'_>,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        span: ash_asc_parser::lexer::Span,
    ) {
        if state.with_depth > 0 {
            return;
        }
        if !matches!(
            op,
            BinOp::EqEq
                | BinOp::BangEq
                | BinOp::EqEqEq
                | BinOp::BangEqEq
                | BinOp::Lt
                | BinOp::LtEq
                | BinOp::Gt
                | BinOp::GtEq
        ) {
            return;
        }
        let lt = self.infer_type(left, state);
        let rt = self.infer_type(right, state);
        let path = self.files[file].clone();
        let null_side = match (&lt, &rt) {
            (Some(l), Some(r)) if l == "Null" && r != "Null" => Some(r.clone()),
            (Some(l), Some(r)) if r == "Null" && l != "Null" => Some(l.clone()),
            _ => None,
        };
        if let Some(other) = null_side {
            if is_numeric(&other) {
                self.diagnostics.push(Diagnostic {
                    path,
                    message: format!(
                        "Comparison between a value with static type {} and a possibly unrelated type {}.{}",
                        printed_type(lt.as_deref().unwrap_or_default()),
                        printed_type(rt.as_deref().unwrap_or_default()),
                        position_trailer(&span),
                    ),
                    span,
                    severity: Severity::Error,
                    code: AscCode::IncompatibleValueComparison,
                });
            } else if other == "Boolean" {
                self.diagnostics.push(Diagnostic {
                    path,
                    message:
                        "Illogical comparison with null.  Variables of type Boolean cannot be null."
                            .to_string(),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadNullComparison,
                });
            }
            return;
        }
        // `undefined` literal on either side.
        let is_undefined = |expr: &Expr| matches!(&unwrapped(expr).kind, ExprKind::Ident(name) if name == "undefined");
        let other_ty = if is_undefined(left) && !is_undefined(right) {
            rt.clone()
        } else if is_undefined(right) && !is_undefined(left) {
            lt.clone()
        } else {
            None
        };
        if let Some(other) = other_ty
            && is_value_type(&other)
        {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Variables of type {other} cannot be undefined. The value undefined will be type coerced to {other} before comparison."
                ),
                span,
                severity: Severity::Warning,
                code: AscCode::BadUndefinedComparison,
            });
        }
    }
}
