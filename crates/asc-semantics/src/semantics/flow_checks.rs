//! Semantics: function-body and value checks with reference-shaped
//! diagnostics (return-value rules, implicit literal coercion, duplicate
//! class definitions).

use super::core::Resolver;
use super::symbols::{BindingKind, Diagnostic, ScopeId, ScopeKind, Severity};
use super::util::position_trailer;
use ash_asc_parser::ast::{Expr, FunctionDef, Stmt, StmtKind};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;
use ash_asc_parser::visit::Visit as _;

impl Resolver {
    /// The existing definition binding for `name` in `scope`, when it is
    /// a definition kind (class/interface/function/var/const/namespace).
    fn existing_def(
        &self,
        scope: ScopeId,
        name: &str,
        is_static: bool,
    ) -> Option<&super::symbols::Binding> {
        self.scopes[scope.0].lookup(name, is_static).filter(|b| {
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
            .existing_def(scope, name, false)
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
                code: AscCode::DuplicateClassDefinition,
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
        let Some(existing) = self.existing_def(scope, name, false) else {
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
            code: AscCode::DuplicateInterfaceDefinition,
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
    /// name, mirroring the reference). Static and instance class
    /// members live in separate trait sets (Java ASC class/instance
    /// builders), so only a same-kind duplicate conflicts.
    pub(crate) fn check_conflict_var(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: ash_ids::Symbol,
        span: Span,
        is_static: bool,
    ) {
        if self.implicit_globals.contains(&(scope, name)) {
            return;
        }
        let dup = self
            .existing_def(scope, name.as_str(), is_static)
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
                code: AscCode::ConflictingNameInNamespace,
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
        let is_static = f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC);
        let existing = self.existing_def(scope, name, is_static).filter(|b| {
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
                code: AscCode::DuplicateFunctionDefinition,
            });
        }
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: "Duplicate function definition.".to_string(),
            span: name_span,
            severity: Severity::Error,
            code: AscCode::DuplicateFunctionDefinition,
        });
        self.dup_func_nodes.insert((file, f.id));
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
        let Some(existing) = self.existing_def(scope, name, false).cloned() else {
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
        let in_void = self.fn_returns.last().is_some_and(|r| {
            r.as_ref()
                .is_some_and(ash_asc_parser::ast::TypeRef::is_void)
        });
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
            .is_some_and(|t| !t.is_void() && !t.is_star());
        if !typed {
            return;
        }
        let Some(body) = &f.body else { return };
        let mut probe = ReturnsValue::default();
        for stmt in body {
            probe.visit_stmt(stmt);
            if probe.found {
                return;
            }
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
}

/// Whether a typed `return <value>;` exists outside nested function bodies
/// (a closure's return is not the outer function's). Visitor form of the
/// former `returns_value` recursion: descends statement
/// structure only — never into expressions, so a nested closure's return
/// (inside a `var` initializer or condition) does not count, exactly as
/// the hand walk behaved.
#[derive(Default)]
struct ReturnsValue {
    found: bool,
}

impl<'ast> ash_asc_parser::visit::Visit<'ast> for ReturnsValue {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if self.found {
            return;
        }
        match &stmt.kind {
            StmtKind::Return { expr: Some(_), .. } => self.found = true,
            StmtKind::Block(stmts) => {
                for stmt in stmts {
                    self.visit_stmt(stmt);
                }
            }
            StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.visit_stmt(then_branch);
                if let Some(other) = else_branch {
                    self.visit_stmt(other);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForIn { body, .. }
            | StmtKind::Labeled { body, .. }
            | StmtKind::With { body, .. } => self.visit_stmt(body),
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    for stmt in &case.body {
                        self.visit_stmt(stmt);
                    }
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.visit_stmt(body);
                for catch in catches {
                    self.visit_stmt(&catch.body);
                }
                if let Some(fin) = finally {
                    self.visit_stmt(fin);
                }
            }
            // A nested closure's return is not the outer function's; anything
            // else without a value (bare `return`, other statements) is not one.
            StmtKind::Return { expr: None, .. }
            | StmtKind::Empty
            | StmtKind::Expr(_)
            | StmtKind::Var(_)
            | StmtKind::Function(_)
            | StmtKind::Class(_)
            | StmtKind::Interface(_)
            | StmtKind::Import(_)
            | StmtKind::Include(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::Break { .. }
            | StmtKind::Continue { .. }
            | StmtKind::Throw(_)
            | StmtKind::SuperCall { .. }
            | StmtKind::DefaultXmlNamespace(_)
            | StmtKind::NamespaceDef { .. }
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::RawText(_)
            | StmtKind::Placeholder(_)
            | StmtKind::Comment(_)
            | StmtKind::Error(_) => {}
        }
    }
}

/// End position of a single-line span (the reference caret for a value is
/// at the token after it). Spans are byte offsets; columns count source
/// columns, which agree for the ASCII value literals this serves.
#[expect(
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
