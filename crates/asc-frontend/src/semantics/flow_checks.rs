//! Semantics: function-body and value checks with reference-shaped
//! diagnostics (return-value rules, implicit literal coercion, duplicate
//! class definitions).

use super::core::Resolver;
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::position_trailer;
use crate::ast::{Expr, ExprKind, FunctionDef, Stmt, TypeExpression};
use crate::lexer::Span;

impl Resolver {
    /// Error when a class name duplicates a class or function already bound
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
        let dup = self.scopes[scope.0].names.get(name).is_some_and(|b| {
            matches!(b.kind, BindingKind::Class | BindingKind::Function) && b.span != name_span
        });
        if dup {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "Duplicate class definition: {name}.{}",
                    position_trailer(&name_span),
                ),
                span: name_span,
                severity: Severity::Error,
            });
        }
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
            });
        }
    }
}

/// Whether a typed `return <value>;` exists outside nested function bodies
/// (a closure's return is not the outer function's).
fn returns_value(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(Some(_)) => true,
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
