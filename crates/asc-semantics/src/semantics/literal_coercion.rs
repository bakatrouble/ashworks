//! Semantics: literal initializer coercion diagnostics
//! (`check_implicit_coercion`, `ConstantEvaluator.java:2627-2655`).

use super::coerce_infer::{const_folded, unwrapped};
use super::core::Resolver;
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::position_trailer;
use ash_asc_parser::ast::{Expr, ExprKind, TypeRef};
use ash_asc_parser::diag::AscCode;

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
    #[expect(
        clippy::too_many_lines,
        reason = "single site mirroring checkDefaultValue plus the Lint Boolean branch; splitting would scatter the site distinction"
    )]
    pub(crate) fn check_implicit_coercion(
        &mut self,
        file: usize,
        declared: &TypeRef,
        init: &Expr,
        at_class_member: bool,
    ) {
        if !declared.args().is_empty() {
            return;
        }
        // `null` initializers: class members fail `checkDefaultValue`
        // (`ConstantEvaluator.java:3041-3179`, numeric/Boolean types
        // reject the null type) with the single 1184 error; locals
        // take the Lint `BadNullAssignment` warning (1103,
        // `LintEvaluator.java:1317` family). String/Object accept.
        if matches!(init.kind, ExprKind::Null) {
            if !matches!(
                declared.head().as_str(),
                "int" | "uint" | "Number" | "Boolean"
            ) {
                return;
            }
            let path = self.files[file].clone();
            if at_class_member {
                self.diagnostics.push(Diagnostic {
                    path,
                    message: format!(
                        "Incompatible default value of type Null where {} is expected.{}",
                        declared.head(),
                        position_trailer(&init.span),
                    ),
                    span: init.span,
                    severity: Severity::Error,
                    code: AscCode::IncompatibleDefaultValue,
                });
            } else {
                self.diagnostics.push(Diagnostic {
                    path,
                    message: format!("null used where a {} value was expected.", declared.head()),
                    span: init.span,
                    severity: Severity::Warning,
                    code: AscCode::BadNullAssignment,
                });
            }
            return;
        }
        // Only value-typed declarations coerce (`*`/object/void accept
        // anything).
        let declared_family = value_family(&declared.head());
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
                    declared.head(),
                    position_trailer(&init.span),
                ),
                span: init.span,
                severity: Severity::Error,
                code: AscCode::IncompatibleDefaultValue,
            });
            if declared.head_is("Boolean") {
                return;
            }
            self.note_no_dup_init(file, init.id);
            // The companion coercion error is static-semantics-gated
            // (`Context.java:765`); the incompatible-default error
            // above (`checkDefaultValue`) fires regardless.
            if self.strict {
                self.diagnostics.push(Diagnostic {
                    path,
                    message: format!(
                        "Implicit coercion of a value of type {actual} to an unrelated type {}.{}",
                        declared.head(),
                        position_trailer(&init.span),
                    ),
                    span: init.span,
                    severity: Severity::Error,
                    code: AscCode::ImplicitCoercion,
                });
            }
            return;
        }
        if declared.head_is("Boolean") {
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
        if self.strict {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {}.{}",
                    declared.head(),
                    position_trailer(&init.span),
                ),
                span: init.span,
                severity: Severity::Error,
                code: AscCode::ImplicitCoercion,
            });
        }
    }
}

impl Resolver {
    /// Parameter-default checks (`ConstantEvaluator`
    /// `PreprocessDefinitionTypeInfo`, `ConstantEvaluator.java:3209-3233`):
    /// a compile-time-constant initializer is checked with
    /// `checkDefaultValue` (1184 on family mismatch, `Null` included);
    /// anything else is `kError_NonConstantParamInitializer` (1047).
    pub(crate) fn check_param_default(
        &mut self,
        file: usize,
        scope: ScopeId,
        declared: Option<&TypeRef>,
        default: &Expr,
    ) {
        let path = self.files[file].clone();
        let Some(actual) = self.param_const_type(scope, default) else {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Parameter initializer unknown or is not a compile-time constant.{}",
                    position_trailer(&default.span)
                ),
                span: default.span,
                severity: Severity::Error,
                code: AscCode::NonConstantParamInitializer,
            });
            return;
        };
        let Some(declared) = declared else { return };
        if !declared.args().is_empty() {
            return;
        }
        let declared_family = value_family(&declared.head());
        if declared_family == 0 {
            return;
        }
        let mismatch = if actual == "Null" {
            matches!(
                declared.head().as_str(),
                "int" | "uint" | "Number" | "Boolean"
            )
        } else if actual == "*" {
            false
        } else {
            value_family(&actual) != declared_family
        };
        if mismatch {
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Incompatible default value of type {actual} where {} is expected.{}",
                    declared.head(),
                    position_trailer(&default.span),
                ),
                span: default.span,
                severity: Severity::Error,
                code: AscCode::IncompatibleDefaultValue,
            });
        }
    }

    /// Compile-time-constant type of a parameter initializer, or
    /// `None` when the initializer has no constant value (1047).
    /// A `const` binding reference folds to its declared type (`*`
    /// when untyped, which `checkDefaultValue` accepts anywhere).
    fn param_const_type(&self, scope: ScopeId, expr: &Expr) -> Option<String> {
        match &unwrapped(expr).kind {
            ExprKind::Bool(_) => Some("Boolean".to_string()),
            ExprKind::Str(_) => Some("String".to_string()),
            ExprKind::Number(text) => Some(
                if text.bytes().any(|b| b == b'.' || b == b'e' || b == b'E') {
                    "Number"
                } else {
                    "int"
                }
                .to_string(),
            ),
            ExprKind::Null => Some("Null".to_string()),
            ExprKind::Ident(name) => {
                let (_, kind) = self.binding_scope_of(scope, name)?;
                if kind != BindingKind::Const {
                    return None;
                }
                Some(
                    self.infer_value_type(scope, expr)
                        .map_or_else(|| "*".to_string(), |t| t.head()),
                )
            }
            ExprKind::Unary { operand, .. } => self.param_const_type(scope, operand),
            ExprKind::Binary { left, right, .. } if const_folded(left) && const_folded(right) => {
                let lt = self.param_const_type(scope, left)?;
                let rt = self.param_const_type(scope, right)?;
                if lt == "String" || rt == "String" {
                    Some("String".to_string())
                } else if value_family(&lt) == 1 && value_family(&rt) == 1 {
                    Some("Number".to_string())
                } else {
                    Some("*".to_string())
                }
            }
            _ => None,
        }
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
