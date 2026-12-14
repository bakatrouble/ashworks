//! Semantics: function-body and value checks with reference-shaped
//! diagnostics (return-value rules, implicit literal coercion, duplicate
//! class definitions).

use super::core::Resolver;
use super::symbols::{BindingKind, Diagnostic, ScopeId, ScopeKind, Severity};
use super::util::position_trailer;
use crate::ast::{Expr, ExprKind, FunctionDef, Stmt, TypeExpression};
use crate::diag::AscCode;
use crate::lexer::Span;

impl Resolver {
    /// The existing definition binding for `name` in `scope`, when it is
    /// a definition kind (class/interface/function/var/const/namespace).
    fn existing_def(&self, scope: ScopeId, name: &str) -> Option<&super::symbols::Binding> {
        self.scopes[scope.0].names.get(name).filter(|b| {
            matches!(
                b.kind,
                BindingKind::Class
                    | BindingKind::Interface
                    | BindingKind::Function
                    | BindingKind::Var
                    | BindingKind::Const
                    | BindingKind::Namespace
            )
        })
    }

    /// Error when a class name duplicates a definition already bound
    /// in the same scope (`Duplicate class definition: X.` at the repeated
    /// name, mirroring the reference). Constructors share their class name
    /// but live in the class scope, so same-scope collisions are genuine
    /// duplicates.
    pub(crate) fn check_dup_class(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        name_span: Span,
    ) {
        let dup = self
            .existing_def(scope, name)
            .is_some_and(|b| b.span.offset < name_span.offset);
        if dup {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "Duplicate class definition: {name}.{}",
                    position_trailer(&name_span),
                ),
                span: name_span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
        }
    }

    /// Error when an interface name duplicates a definition already bound
    /// in the same scope (`Duplicate interface definition: X.` at the
    /// repeated name). A duplicate against a class additionally trips
    /// the reference's two `FA::InterfaceDefinitionNode has no slot`
    /// internal errors at the same span (measured).
    pub(crate) fn check_dup_interface(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        name_span: Span,
    ) {
        let Some(existing) = self.existing_def(scope, name) else {
            return;
        };
        if existing.span.offset >= name_span.offset {
            return;
        }
        let over_class = existing.kind == BindingKind::Class;
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!(
                "Duplicate interface definition: {name}.{}",
                position_trailer(&name_span),
            ),
            span: name_span,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
        if over_class {
            for _ in 0..2 {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: format!(
                        "internal error in FA::InterfaceDefinitionNode has no slot{}",
                        position_trailer(&name_span),
                    ),
                    span: name_span,
                    severity: Severity::Error,
                    code: AscCode::Uncoded,
                });
            }
        }
    }

    /// Error when a `var`/`const` name duplicates a definition already
    /// bound in the same scope at package/class level (`A conflict
    /// exists with definition X in namespace internal.` at the repeated
    /// name, mirroring the reference).
    pub(crate) fn check_conflict_var(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        span: Span,
    ) {
        if self.implicit_globals.contains(&(scope, name.to_string())) {
            return;
        }
        let dup = self
            .existing_def(scope, name)
            .is_some_and(|b| b.span.offset < span.offset);
        if dup {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "A conflict exists with definition {name} in namespace internal.{}",
                    position_trailer(&span),
                ),
                span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
        }
    }

    /// Error when a function name duplicates a non-function definition
    /// already bound in the same scope (`Duplicate function definition.`
    /// at the repeated name). Function-vs-function collisions keep the
    /// accessor-aware check in `checks.rs`.
    pub(crate) fn check_dup_function_def(&mut self, file: usize, scope: ScopeId, f: &FunctionDef) {
        let Some(name) = &f.name else {
            return;
        };
        let name_span = f.name_span.unwrap_or(f.span);
        let existing = self.existing_def(scope, name).filter(|b| {
            b.span.offset < name_span.offset && !matches!(b.kind, BindingKind::Function)
        });
        let Some(existing) = existing else {
            return;
        };
        let existing = existing.clone();
        // A plain method colliding with a var/const slot in the same
        // class reports the trait incompatibility first (measured);
        // accessors and package-level collisions do not.
        if self.scopes[scope.0].kind == ScopeKind::Class
            && matches!(existing.kind, BindingKind::Var | BindingKind::Const)
            && !f.is_getter
            && !f.is_setter
        {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!("Incompatible override.{}", position_trailer(&name_span)),
                span: name_span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
        }
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: "Duplicate function definition.".to_string(),
            span: name_span,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
    }

    /// Error when a `namespace` definition repeats a name already bound
    /// in the same scope. The message follows the *existing* binding's
    /// kind and (except for namespace-vs-namespace) lands on the existing
    /// binding's span, mirroring the reference.
    pub(crate) fn check_dup_namespace_def(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        name_span: Span,
    ) {
        let Some(existing) = self.existing_def(scope, name).cloned() else {
            return;
        };
        if existing.span.offset >= name_span.offset {
            return;
        }
        let (message, span) = if existing.kind == BindingKind::Namespace {
            (
                format!(
                    "Duplicate namespace definition.{}",
                    position_trailer(&name_span)
                ),
                name_span,
            )
        } else {
            let message = match existing.kind {
                BindingKind::Class => format!(
                    "Duplicate class definition: {name}.{}",
                    position_trailer(&existing.span)
                ),
                BindingKind::Interface => format!(
                    "Duplicate interface definition: {name}.{}",
                    position_trailer(&existing.span)
                ),
                BindingKind::Function => "Duplicate function definition.".to_string(),
                _ => format!(
                    "A conflict exists with definition {name} in namespace internal.{}",
                    position_trailer(&existing.span)
                ),
            };
            (message, existing.span)
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message,
            span,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
    }

    /// Error for `return <value>;` inside a `void` function, at the end of
    /// the value (`Return value must be undefined.`, mirroring the
    /// reference caret at the `;`).
    pub(crate) fn check_return_value(&mut self, file: usize, value: &Expr) {
        let in_void = self
            .fn_returns
            .last()
            .is_some_and(|r| r.as_deref() == Some("void"));
        if !in_void {
            return;
        }
        let end = value_end(&value.span);
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("Return value must be undefined.{}", position_trailer(&end)),
            span: end,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
    }

    /// Error when a typed (non-`void`, non-`*`) function with a body never
    /// returns a value (`Function does not return a value.` at the closing
    /// `}`, mirroring the reference).
    pub(crate) fn check_missing_return(&mut self, file: usize, f: &FunctionDef) {
        let typed = f
            .sig
            .return_type
            .as_ref()
            .is_some_and(|t| t.base != "void" && t.base != "*");
        if !typed {
            return;
        }
        let Some(body) = &f.body else { return };
        if body.iter().any(returns_value) {
            return;
        }
        let Some(close) = f.close_span else { return };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!(
                "Function does not return a value.{}",
                position_trailer(&close),
            ),
            span: close,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
    }

    /// Error for a value-typed `var` initialized with a literal of an
    /// unrelated value type (`Implicit coercion of a value of type String
    /// to an unrelated type int.`, at the value like the reference).
    pub(crate) fn check_implicit_coercion(
        &mut self,
        file: usize,
        declared: &TypeExpression,
        init: &Expr,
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
        if value_family(actual) != declared_family {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {}.{}",
                    declared.base,
                    position_trailer(&init.span),
                ),
                span: init.span,
                severity: Severity::Error,
                code: AscCode::Uncoded,
            });
        }
    }
}

/// Whether a typed `return <value>;` exists outside nested function bodies
/// (a closure's return is not the outer function's).
fn returns_value(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return { expr: Some(_), .. } => true,
        // A nested closure's return is not the outer function's; anything
        // else without a value (bare `return`, other statements) is not one.
        Stmt::Block(stmts) => stmts.iter().any(returns_value),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => returns_value(then_branch) || else_branch.as_deref().is_some_and(returns_value),
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForIn { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::With { body, .. } => returns_value(body),
        Stmt::Switch { cases, .. } => cases.iter().any(|c| c.body.iter().any(returns_value)),
        Stmt::Try {
            body,
            catches,
            finally,
        } => {
            returns_value(body)
                || catches.iter().any(|c| returns_value(&c.body))
                || finally.as_deref().is_some_and(returns_value)
        }
        _ => false,
    }
}

/// End position of a single-line span (the reference caret for a value is
/// at the token after it). Spans are byte offsets; columns count source
/// columns, which agree for the ASCII value literals this serves.
#[allow(
    clippy::cast_possible_truncation,
    reason = "spans are far below 4 GiB; columns agree for the ASCII literals served"
)]
fn value_end(span: &Span) -> Span {
    Span {
        offset: span.offset + span.len,
        len: 0,
        line: span.line,
        column: span.column + span.len as u32,
    }
}

/// Value-type family for implicit-coercion comparison (`*` and anything
/// else never coerce): numerics together, `String` and `Boolean` apart.
fn value_family(ty: &str) -> u8 {
    match ty {
        "int" | "uint" | "Number" => 1,
        "String" => 2,
        "Boolean" => 3,
        _ => 0,
    }
}
