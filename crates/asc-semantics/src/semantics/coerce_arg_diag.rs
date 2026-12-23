//! Semantics: per-argument diagnostics (`Context.coerce` for
//! value types, `Context.java:765-789`, plus the Null/Boolean
//! Lint warnings of `LintEvaluator.java:1310-1325`).

use super::argument_coercions::{is_numeric, is_value_type, printed_type};
use super::coerce_infer::unwrapped;
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::type_lattice::is_any;
use ash_asc_parser::ast::{Expr, ExprKind};
use ash_asc_parser::diag::AscCode;

impl Resolver {
    /// Null/Boolean Lint prefix (`LintEvaluator.java:1310-1325`).
    fn arg_null_bool_diag(
        &mut self,
        path: &str,
        expected: &str,
        actual: &str,
        arg: &Expr,
        span: ash_asc_parser::lexer::Span,
    ) -> bool {
        if actual == "Null" {
            if matches!(unwrapped(arg).kind, ExprKind::Null)
                && (is_numeric(expected) || expected == "Boolean")
            {
                self.diagnostics.push(Diagnostic {
                    path: path.to_string(),
                    message: format!("null used where a {expected} value was expected."),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadNullAssignment,
                });
            }
            return true;
        }
        if expected == "Boolean" {
            if actual != "Object" && (is_value_type(actual) || actual == "void") {
                self.diagnostics.push(Diagnostic {
                    path: path.to_string(),
                    message: format!(
                        "{actual} used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                    ),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadBoolAssignment,
                });
            }
            return true;
        }
        false
    }

    /// One argument against its declared parameter type
    /// (`Context.coerce` for value types; the Lint warnings live
    /// in `arg_null_bool_diag`).
    pub(crate) fn arg_coerce_diag(
        &mut self,
        file: usize,
        expected: &str,
        actual: &str,
        arg: &Expr,
    ) {
        if is_any(expected) || is_any(actual) || expected == actual {
            return;
        }
        let path = self.files[file].clone();
        let span = arg.span;
        if self.arg_null_bool_diag(&path, expected, actual, arg, span) {
            return;
        }
        if expected == "Object" {
            return;
        }
        if expected == "uint" && super::coerce_walk::is_negative_number_literal(arg) {
            self.diagnostics.push(Diagnostic {
                path,
                message: "Negative value used where a uint (non-negative) value is expected."
                    .to_string(),
                span,
                severity: Severity::Warning,
                code: AscCode::NegativeUintLiteral,
            });
            return;
        }
        // Remaining arms are `Context.coerce` compatibility
        // errors, gated on static semantics (`Context.java:765`).
        if !self.strict {
            return;
        }
        if actual == "Object" && !super::vector_coerce::is_vector_type(expected) {
            self.diagnostics.push(Diagnostic {
                    path,
                    message: format!(
                        "Implicit coercion of a value with static type Object to a possibly unrelated type {}.{}",
                        printed_type(expected),
                        position_trailer(&span),
                    ),
                    span,
                    severity: Severity::Error,
                    code: AscCode::ImplicitCoercionToSubtype,
                });
            return;
        }
        // Vector-family pairings at argument sites (fresh-`new`
        // widening still applies, `Context.java:770`).
        if let Some((body, subtype)) = super::vector_coerce::vector_target_diag(expected, actual)
            && !(matches!(unwrapped(arg).kind, ExprKind::New { .. })
                && super::vector_coerce::vector_widening(expected, actual))
        {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!("{body}.{}", position_trailer(&span)),
                span,
                severity: Severity::Error,
                code: if subtype {
                    AscCode::ImplicitCoercionToSubtype
                } else {
                    AscCode::ImplicitCoercion
                },
            });
            return;
        }
        // Unrelated-type error (`Context.java:788`): value-typed
        // actuals only (XML→String transparent, `:779-782`).
        let value_actual = is_value_type(actual) && actual != "Object" || actual == "void";
        if !value_actual {
            return;
        }
        if expected == "String" && (actual == "XML" || actual == "XMLList") {
            return;
        }
        if is_numeric(expected) && is_numeric(actual) {
            return;
        }
        self.diagnostics.push(Diagnostic {
            path,
            message: format!(
                "Implicit coercion of a value of type {} to an unrelated type {}.{}",
                printed_type(actual),
                printed_type(expected),
                position_trailer(&span),
            ),
            span,
            severity: Severity::Error,
            code: AscCode::ImplicitCoercion,
        });
    }
}
