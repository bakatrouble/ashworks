//! Semantics: reference-shaped declaration/assignment/accessor diagnostics
//! (mirrors `FlowAnalyzer` / `ConstantEvaluator` checks).
//!
//! Covered: `Duplicate variable definition.`, `More than one argument named
//! 'x' specified.…`, duplicate function, const/conditional assignment, etc.

use super::core::Resolver;
use super::core::{Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use super::util::{
    off_strict_silent, position_trailer, printed_ty, starts_uppercase, type_short_span,
    unresolved_code,
};
use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{Expr, ExprKind, FunctionDef, Stmt, StmtKind};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;

impl Resolver {
    /// One `Warning: Duplicate variable definition.` at `span`.
    pub(crate) fn warn_duplicate_variable(&mut self, file: usize, span: Span) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: "Duplicate variable definition.".to_string(),
            span,
            severity: Severity::Warning,
            code: AscCode::DuplicateVariableDef,
        });
    }

    /// Warn when `name` already binds a `var`/`const` in `scope` from a
    /// *different* explicit declaration. Re-binds of the same declaring
    /// node are the collector revisiting one node; bindings born from
    /// bare assignments (sloppy-mode globals) are hoisted references,
    /// not duplicates.
    pub(crate) fn check_dup_var(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: ash_ids::Symbol,
        span: Span,
        decl_node: NodeId,
    ) {
        let dup = self.scopes[scope.0]
            .names
            .get(name.as_str())
            .is_some_and(|b| {
                matches!(b.kind, BindingKind::Var | BindingKind::Const)
                    && b.node != decl_node
                    && !self.implicit_globals.contains(&(scope, name))
            });
        if dup {
            self.warn_duplicate_variable(file, span);
        }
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
                code: AscCode::DuplicateArgumentNames,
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
            *name,
            member_namespace(&f.attrs).to_string(),
            f.is_getter,
            f.is_setter,
            f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC),
        );
        // Node identity, not span: a revisit of this same
        // `FunctionDef` node (pre-bind + collect) has the same
        // `(file, NodeId)` and never reports; a distinct declaration
        // of the same key always does.
        let identity = (file, f.id);
        if let Some(first) = self.func_decls.get(&key) {
            if *first != identity {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: "Duplicate function definition.".to_string(),
                    span: name_span,
                    severity: Severity::Error,
                    code: AscCode::DuplicateFunctionDefinition,
                });
                self.dup_func_nodes.insert(identity);
            }
        } else {
            self.func_decls.insert(key, identity);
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
                        code: AscCode::AssignmentWithinConditional,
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
            if let StmtKind::Function(f) = &member.kind
                && let Some(name) = &f.name
            {
                if f.is_getter {
                    getters.insert(name.as_str(), f);
                } else if f.is_setter {
                    setters.insert(name.as_str(), f);
                }
            }
        }
        // Sorted by name: `getters` iteration order is per-process
        // random and would permute the diagnostics below.
        let mut names: Vec<&str> = getters.keys().copied().collect();
        names.sort_unstable();
        for name in names {
            let getter = getters[name];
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
                    code: AscCode::Uncoded,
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
                    code: AscCode::Uncoded,
                });
            }
        }
    }
}

/// Effective member namespace: the user-namespace qualifier attr when
/// present (`ruffle` in `ruffle function method()`), else the default
/// (public) namespace. Keyword attrs never count as namespaces.
fn member_namespace(attrs: &ash_asc_parser::ast::Attrs) -> &str {
    attrs
        .words()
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
        .map_or("", |a| a.as_str())
}

impl Resolver {
    /// Phrase one unresolved use as a diagnostic, mirroring the
    /// reference's strict-method / undefined-property / unknown-type /
    /// unknown-namespace texts (see the per-kind comments).
    #[expect(
        clippy::too_many_lines,
        reason = "one phrasing arm per use kind, mirroring the reference error sites"
    )]
    pub(crate) fn unresolved(&mut self, use_: &Use, name: &str) {
        // Static-semantics gate (`SymbolTable.java:224`): off-strict,
        // lowercase loads and plain undefined calls stay silent
        // (dynamic lookup); uppercase warnings below still apply.
        if !self.strict && off_strict_silent(use_.kind, name, self.binds_name(use_.scope, name)) {
            return;
        }
        let (message, severity) = match use_.kind {
            // Qualified value paths never diagnose (dependencies only).
            // Member assignment targets are decided by
            // `check_assign_member_use` before this path.
            UseKind::QualifiedLoad
            | UseKind::AssignMember
            | UseKind::IncrementOperand
            | UseKind::DecrementOperand
            | UseKind::LoadMember
            | UseKind::SuperExpression
            | UseKind::SuperStatement => return,
            // Assignment targets are decided by
            // `check_assign_target_use` before this path; phrasing
            // kept identical if ever routed here.
            UseKind::AssignTarget | UseKind::AssignTargetCompound => (
                format!("Access of undefined property {name}."),
                Severity::Error,
            ),
            UseKind::Base => (
                format!("unresolved base/interface `{name}`"),
                Severity::Error,
            ),
            // A lowercase bare load that resolves nowhere is a strict
            // error (`kError_UndefinedProperty` 1120); UpperCamel names
            // may be off-path sibling types (open world).
            UseKind::Load | UseKind::CallBase => load_unresolved_phrase(name),
            // Type names go through the compiled type table: with a
            // driver catalog (closed world) a rejected name is the
            // reference `kError_UnknownType` 1046, an error even with
            // `-strict=false`; without one the open-world warning stands.
            UseKind::Type | UseKind::CastAs | UseKind::CastIs | UseKind::CastInstanceOf
                if self.closed_world =>
            {
                let (shown, span) = type_short_span(name, &use_.span);
                (
                    format!(
                        "Type was not found or was not a compile-time constant: {shown}.{}",
                        position_trailer(&span),
                    ),
                    Severity::Error,
                )
            }
            UseKind::Type | UseKind::CastAs | UseKind::CastIs | UseKind::CastInstanceOf => {
                (format!("unresolved type `{name}`"), Severity::Warning)
            }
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
            UseKind::MemberAccess | UseKind::StoreMemberAccess => (
                format!(
                    "Access of possibly undefined property {name} through a reference with static type {}.{}",
                    self.receiver_type_name(use_),
                    position_trailer(&use_.span),
                ),
                Severity::Error,
            ),
        };
        // `kError_UnfoundProperty` (1120, `ErrorConstants.java:113`) from the
        // use kind, never from the message rendered above.
        let unfound =
            matches!(use_.kind, UseKind::Load | UseKind::CallBase) && !starts_uppercase(name);
        let code = unresolved_code(use_.kind, unfound, severity);
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message,
            span: use_.span,
            severity,
            code,
        });
    }
}

/// Phrase a bare-load (`Load`/`CallBase`) unresolved use: dotted
/// chains diagnose on the head segment only (`helpers` in
/// `helpers.Util.run(…)`); uppercase heads warn (open-world
/// sibling types), lowercase heads error.
fn load_unresolved_phrase(name: &str) -> (String, Severity) {
    let head = name.split('.').next().unwrap_or(name);
    if starts_uppercase(head) {
        (format!("unresolved name `{name}`"), Severity::Warning)
    } else {
        (
            format!("Access of undefined property {head}."),
            Severity::Error,
        )
    }
}
