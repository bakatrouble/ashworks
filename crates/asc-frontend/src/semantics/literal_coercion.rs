//! Semantics: literal initializer coercion diagnostics
//! (`check_implicit_coercion`, `ConstantEvaluator.java:2627-2655`).

use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::ast::{Expr, ExprKind, TypeExpression};
use crate::diag::AscCode;

impl Resolver {
    /// Literal-coercion diagnostics for a value-typed `var` initializer.
    ///
    /// Class members mirror the reference's two evaluations
    /// (`ConstantEvaluator.evaluate(VariableBindingNode)`,
    /// `ConstantEvaluator.java:2627-2655`, plus the instance-initializer
    /// set evaluation at `ConstantEvaluator.java:3611`): an incompatible
    /// constant default (`kError_IncompatibleDefaultValue`, 1184, via
    /// `checkDefaultValue` at `ConstantEvaluator.java:3041-3179` — other
    /// value family than the declared type) and the instance-init
    /// implicit coercion (1067), except into `Boolean` where
    /// `Context.coerce` stays silent (`Context.java:767`) and the Lint
    /// pass never runs after the binding error (`As3Compiler.java:
    /// 792-795`). Locals into `Boolean` take the Lint warning instead
    /// (`kWarning_BadBoolAssignment_specific`, 3591,
    /// `LintEvaluator.java:898-902`); other locals take the implicit
    /// coercion error.
    pub(crate) fn check_implicit_coercion(
        &mut self,
        file: usize,
        declared: &TypeExpression,
        init: &Expr,
        at_class_member: bool,
    ) {
        if !declared.args.is_empty() {
            return;
        }
        // Only value-typed declarations coerce (`*`/object/void accept
        // anything; `null` has no literal family of its own here).
        let declared_family = value_family(&declared.base);
        if declared_family == 0 {
            return;
        }
        let actual = match &init.kind {
            ExprKind::Str(_) => "String",
            ExprKind::Bool(_) => "Boolean",
            ExprKind::Number(text) => {
                if text.bytes().any(|b| b == b'.' || b == b'e' || b == b'E') {
                    "Number"
                } else {
                    "int"
                }
            }
            _ => return,
        };
        if value_family(actual) == declared_family {
            return;
        }
        let path = self.files[file].clone();
        if at_class_member {
            self.diagnostics.push(Diagnostic {
                path: path.clone(),
                message: format!(
                    "Incompatible default value of type {actual} where {} is expected.{}",
                    declared.base,
                    position_trailer(&init.span),
                ),
                span: init.span,
                severity: Severity::Error,
                code: AscCode::IncompatibleDefaultValue,
            });
            if declared.base == "Boolean" {
                return;
            }
            self.no_dup_spans.push(init.span);
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {}.{}",
                    declared.base,
                    position_trailer(&init.span),
                ),
                span: init.span,
                severity: Severity::Error,
                code: AscCode::ImplicitCoercion,
            });
            return;
        }
        if declared.base == "Boolean" {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "{actual} used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                ),
                span: init.span,
                severity: Severity::Warning,
                code: AscCode::BadBoolAssignment,
            });
            return;
        }
        self.diagnostics.push(Diagnostic {
            path,
            message: format!(
                "Implicit coercion of a value of type {actual} to an unrelated type {}.{}",
                declared.base,
                position_trailer(&init.span),
            ),
            span: init.span,
            severity: Severity::Error,
            code: AscCode::ImplicitCoercion,
        });
    }
}

/// Value-type family for implicit-coercion comparison (`*` and anything
/// else never coerce): numerics together, `String` and `Boolean` apart.
pub(crate) fn value_family(ty: &str) -> u8 {
    match ty {
        "int" | "uint" | "Number" => 1,
        "String" => 2,
        "Boolean" => 3,
        _ => 0,
    }
}
