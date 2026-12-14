//! Semantics: Reference-shaped diagnostics for declarations, assignments,
//! and accessors (mirrors `FlowAnalyzer` / `ConstantEvaluator` checks that
//! the resolver now covers).
//!
//! Covered, with the exact reference text and position:
//!
//! * `var` redeclared in one scope → `Warning: Duplicate variable
//!   definition.` at the repeated name.
//! * parameter redeclared in one signature → `Warning: More than one
//!   argument named 'x' specified.  References to that argument will always
//!   resolve to the last one.` at the repeated name.
//! * function redeclared with the same accessor kind → `Error: Duplicate
//!   function definition.` at the repeated name (getter/setter pairs are
//!   one property, not duplicates).
//! * assignment to a `const` binding → `Error: Illegal assignment to a
//!   variable specified as constant.` at the target.
//! * top-level `=` in an `if`/`while`/`do-while`/`for` condition →
//!   `Warning: Assignment within conditional.  Did you mean == instead of
//!   =?` at the assignment.
//! * getter return type vs setter value type mismatch → `Error: Accessor
//!   types must match.` at each mismatching type annotation.

use super::core::Resolver;
use super::core::{Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::{position_trailer, print_ty, starts_uppercase};
use crate::ast::{Expr, ExprKind, FunctionDef, Stmt, TypeExpression};
use crate::lexer::Span;

impl Resolver {
    /// One `Warning: Duplicate variable definition.` at `span`.
    pub(crate) fn warn_duplicate_variable(&mut self, file: usize, span: Span) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: "Duplicate variable definition.".to_string(),
            span,
            severity: Severity::Warning,
        });
    }

    /// Warn when `name` already binds a `var`/`const` in `scope` from a
    /// *different* explicit declaration. Same-span re-binds are the
    /// collector revisiting one node; bindings born from bare assignments
    /// (sloppy-mode globals) are hoisted references, not duplicates.
    pub(crate) fn check_dup_var(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        span: Span,
        decl_span: Span,
    ) {
        let dup = self.scopes[scope.0].names.get(name).is_some_and(|b| {
            matches!(b.kind, BindingKind::Var | BindingKind::Const)
                && b.span != decl_span
                && !self.implicit_globals.contains(&(scope, name.to_string()))
        });
        if dup {
            self.warn_duplicate_variable(file, span);
        }
    }

    /// `Warning: variable 'name' has no type declaration.` for a `var`
    /// binding without a type annotation (`LintEvaluator` id 1009,
    /// `kWarning_NoTypeDecl_specific`; `Parser.parseTypedIdentifier` sets
    /// `no_anno` only when the colon is absent, so `var x:*` stays quiet).
    pub(crate) fn warn_missing_type(&mut self, file: usize, span: Span, name: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("variable '{name}' has no type declaration."),
            span,
            severity: Severity::Warning,
        });
    }

    /// `Warning: parameter 'name' has no type declaration.` for a
    /// function/catch parameter without a type annotation (rest
    /// parameters and `*` annotations stay quiet, like the variable
    /// rule `var x:*`).
    pub(crate) fn warn_missing_param_type(&mut self, file: usize, span: Span, name: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("parameter '{name}' has no type declaration."),
            span,
            severity: Severity::Warning,
        });
    }

    /// Warn when `name` already binds a parameter in `scope`.
    /// Parameters bind once each, so any existing same-scope binding is a
    /// previous parameter (a previous `var` in the same function scope
    /// shares the activation too — the reference warns for both).
    pub(crate) fn check_dup_param(&mut self, file: usize, scope: ScopeId, name: &str, span: Span) {
        if self.scopes[scope.0].names.contains_key(name) {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: format!(
                    "More than one argument named '{name}' specified.  References to that argument will always resolve to the last one."
                ),
                span,
                severity: Severity::Warning,
            });
        }
    }

    /// Error when `name` already declares a function of the same accessor
    /// kind in the same namespace in `scope` from a different declaration.
    /// Getter/setter pairs share a property name without conflicting, and
    /// user-namespace qualifiers (`ruffle function method()` vs `public
    /// function method()`) live in different namespaces. Anonymous
    /// functions never conflict.
    pub(crate) fn check_dup_function(&mut self, file: usize, scope: ScopeId, f: &FunctionDef) {
        let Some(name) = &f.name else {
            return;
        };
        let name_span = f.name_span.unwrap_or(f.span);
        let key = (
            scope,
            name.clone(),
            member_namespace(&f.attrs).to_string(),
            f.is_getter,
            f.is_setter,
        );
        if let Some(first) = self.func_decls.get(&key) {
            if *first != name_span {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: "Duplicate function definition.".to_string(),
                    span: name_span,
                    severity: Severity::Error,
                });
            }
        } else {
            self.func_decls.insert(key, name_span);
        }
    }

    /// Error when assigning to a `const` binding.
    pub(crate) fn check_const_assign(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: &str,
        span: Span,
    ) {
        let is_const = matches!(
            self.binding_scope_of(scope, name),
            Some((_, BindingKind::Const))
        );
        if is_const {
            self.diagnostics.push(Diagnostic {
                path: self.files[file].clone(),
                message: "Illegal assignment to a variable specified as constant.".to_string(),
                span,
                severity: Severity::Error,
            });
        }
    }

    /// Warn on a top-level `=` in a loop/branch condition (one warning per
    /// condition, parens transparent).
    pub(crate) fn check_assign_in_cond(&mut self, file: usize, scope: ScopeId, cond: &Expr) {
        let mut probe = cond;
        loop {
            match &probe.kind {
                ExprKind::Paren(items) if items.len() == 1 => probe = &items[0],
                ExprKind::Assign { .. } => {
                    self.diagnostics.push(Diagnostic {
                        path: self.files[file].clone(),
                        message: "Assignment within conditional.  Did you mean == instead of =?"
                            .to_string(),
                        span: probe.span,
                        severity: Severity::Warning,
                    });
                    let _ = scope;
                    return;
                }
                _ => return,
            }
        }
    }

    /// Error when a getter/setter pair disagrees on the property type
    /// (getter return type vs setter value type, printed form).
    pub(crate) fn check_class_accessors(&mut self, file: usize, members: &[Stmt]) {
        use std::collections::HashMap;
        let mut getters: HashMap<&str, &FunctionDef> = HashMap::new();
        let mut setters: HashMap<&str, &FunctionDef> = HashMap::new();
        for member in members {
            if let Stmt::Function(f) = member
                && let Some(name) = &f.name
            {
                if f.is_getter {
                    getters.insert(name.as_str(), f);
                } else if f.is_setter {
                    setters.insert(name.as_str(), f);
                }
            }
        }
        for (name, getter) in &getters {
            let Some(setter) = setters.get(name) else {
                continue;
            };
            let get_ty = printed_ty(getter.sig.return_type.as_ref());
            let set_ty = setter
                .sig
                .params
                .first()
                .map_or("*".to_string(), |p| printed_ty(p.ty.as_ref()));
            if get_ty != set_ty {
                let get_span = getter
                    .sig
                    .return_type
                    .as_ref()
                    .map_or(getter.name_span.unwrap_or(getter.span), |t| t.span);
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: "Accessor types must match.".to_string(),
                    span: get_span,
                    severity: Severity::Error,
                });
                let set_span = setter
                    .sig
                    .params
                    .first()
                    .and_then(|p| p.ty.as_ref())
                    .map_or(setter.name_span.unwrap_or(setter.span), |t| t.span);
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: "Accessor types must match.".to_string(),
                    span: set_span,
                    severity: Severity::Error,
                });
            }
        }
    }
}

/// Effective member namespace: the user-namespace qualifier attr when
/// present (`ruffle` in `ruffle function method()`), else the default
/// (public) namespace. Keyword attrs never count as namespaces.
fn member_namespace(attrs: &[String]) -> &str {
    attrs
        .iter()
        .find(|a| {
            !matches!(
                a.as_str(),
                "public"
                    | "private"
                    | "protected"
                    | "internal"
                    | "static"
                    | "final"
                    | "override"
                    | "dynamic"
                    | "native"
                    | "get"
                    | "set"
            )
        })
        .map_or("", String::as_str)
}

/// Printed form of a type annotation for accessor comparison (`*` when
/// absent, matching the untyped default).
fn printed_ty(ty: Option<&TypeExpression>) -> String {
    ty.map_or_else(|| "*".to_string(), print_ty)
}

impl Resolver {
    /// Phrase one unresolved use as a diagnostic, mirroring the
    /// reference's strict-method / undefined-property / unknown-type /
    /// unknown-namespace texts (see the per-kind comments).
    pub(crate) fn unresolved(&mut self, use_: &Use, name: &str) {
        let (message, severity) = match use_.kind {
            // Qualified value paths never diagnose (dependencies only).
            UseKind::QualifiedLoad => return,
            UseKind::Base => (
                format!("unresolved base/interface `{name}`"),
                Severity::Error,
            ),
            // A lowercase bare load that resolves nowhere is a strict
            // error (`kError_UndefinedProperty`: "Access of undefined
            // property %s.", id 1120). UpperCamel names may be off-path
            // sibling types (the open-world rule); only calls are strict
            // for them.
            UseKind::Load | UseKind::CallBase => {
                if starts_uppercase(name) {
                    (format!("unresolved name `{name}`"), Severity::Warning)
                } else {
                    (
                        format!("Access of undefined property {name}."),
                        Severity::Error,
                    )
                }
            }
            // Type names go through the compiled type table: with a
            // driver catalog (closed world) a name the resolver,
            // catalog, and sibling tables all reject is the reference
            // `kError_UnknownType` 1046, an error even with
            // `-strict=false`. Without a catalog the open-world warning
            // stands (an off-path sibling may define the type).
            UseKind::Type if self.closed_world => (
                format!(
                    "Type was not found or was not a compile-time constant: {name}.{}",
                    position_trailer(&use_.span),
                ),
                Severity::Error,
            ),
            UseKind::Type => (format!("unresolved type `{name}`"), Severity::Warning),
            UseKind::Qualifier => (format!("unresolved qualifier `{name}`"), Severity::Warning),
            // Analysis-side `ns::name` resolution: the reference
            // `kError_UndefinedNamespace` (id 1043, "Undefined namespace.")
            // raised by `FlowAnalyzer.evaluate(QualifiedIdentifierNode)`
            // (`FlowAnalyzer.java:335-341`) when a user-namespace
            // qualifier resolves to no namespace value.
            UseKind::NamespaceQualifier => ("Undefined namespace.".to_string(), Severity::Error),
            UseKind::UseDirective => (
                "Namespace was not found or is not a compile-time constant.".to_string(),
                Severity::Error,
            ),
            UseKind::BareCall => {
                if starts_uppercase(name) && !self.binds_name(use_.scope, name) {
                    // Possible off-path sibling type used as a cast
                    // (an uppercase, unbound name): nothing binds the
                    // name, so it may be a type in a file off the source
                    // path — keep the open-world warning instead of
                    // erroring (the reference stays silent here too). A
                    // binding that is definitely not a type (a broken
                    // import) errors like any other call.
                    (format!("unresolved name `{name}`"), Severity::Warning)
                } else {
                    (
                        format!(
                            "Call to a possibly undefined method {name}.{}",
                            position_trailer(&use_.span),
                        ),
                        Severity::Error,
                    )
                }
            }
            // `new X(…)`: an unbound UpperCamel `new` target is the
            // reference `kError_Strict_PlainUndefinedMethod` 1119 under
            // `-strict` ("Call to a possibly undefined method X."), and
            // stays silent off-strict (the open-world warning; the
            // `22_construct_interface_verifyerror.as` sample relies on the
            // non-strict silence for an undefined `ITest`). Instantiating
            // a name that resolves to a known interface is handled in
            // `check_use`, where the binding is visible.
            UseKind::NewCall => {
                if starts_uppercase(name) && !self.binds_name(use_.scope, name) {
                    if self.strict {
                        (
                            format!(
                                "Call to a possibly undefined method {name}.{}",
                                position_trailer(&use_.span),
                            ),
                            Severity::Error,
                        )
                    } else {
                        (format!("unresolved name `{name}`"), Severity::Warning)
                    }
                } else {
                    (
                        format!(
                            "Call to a possibly undefined method {name}.{}",
                            position_trailer(&use_.span),
                        ),
                        Severity::Error,
                    )
                }
            }
            UseKind::MethodCall => (
                format!(
                    "Call to a possibly undefined method {name} through a reference with static type {}.{}",
                    self.receiver_type_name(use_),
                    position_trailer(&use_.span),
                ),
                Severity::Error,
            ),
            // Explicit-`this` member read/write (`kError_Strict_UndefinedProperty`):
            // same receiver rules as the method-call phrasing above.
            UseKind::MemberAccess => (
                format!(
                    "Access of possibly undefined property {name} through a reference with static type {}.{}",
                    self.receiver_type_name(use_),
                    position_trailer(&use_.span),
                ),
                Severity::Error,
            ),
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message,
            span: use_.span,
            severity,
        });
    }
}
