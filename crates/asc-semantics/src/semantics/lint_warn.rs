//! Lint warnings emitted during declaration collection
//! (`LintEvaluator.java` family: missing type declarations and
//! missing namespace declarations). Split from `checks` for the
//! 400-line layout.

use super::core::Resolver;
use super::symbols::{Diagnostic, ScopeId, ScopeKind, Severity};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;

impl Resolver {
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
            code: AscCode::NoTypeDecl,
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
            code: AscCode::NoTypeDecl,
        });
    }

    /// `Warning: return value for function 'name' has no type
    /// declaration.` (`LintEvaluator.java:2026`, signature-node
    /// position minus two; constructors exempt via `$construct`).
    /// Only parser-produced signatures carry the recorded span, so
    /// synthetic programs stay silent.
    pub(crate) fn warn_missing_return_type(&mut self, file: usize, span: Span, name: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("return value for function '{name}' has no type declaration."),
            span,
            severity: Severity::Warning,
            code: AscCode::NoTypeDecl,
        });
    }

    /// `kWarning_MissingNamespaceDecl_specific` (1085,
    /// `LintEvaluator.java:1828` var / `:1873` function / `:2442`
    /// class): a definition at package/class level with no access
    /// modifier (`public`/`private`/`protected`/`internal`/user
    /// namespace) is scoped to the default namespace. `scope` is the
    /// definition's hoisted scope; the printable parent is the class
    /// colon QName at class level, the package name at package level
    /// (`getPrintableName() + ":"` at the Java sites).
    pub(crate) fn warn_missing_namespace_decl(
        &mut self,
        file: usize,
        scope: ScopeId,
        kind: &str,
        name: &str,
        attrs: &ash_asc_parser::ast::Attrs,
        span: Span,
    ) {
        if !matches!(
            self.scopes[scope.0].kind,
            ScopeKind::Class | ScopeKind::Package
        ) {
            return;
        }
        let has_access = attrs.words().any(|a| {
            !ash_asc_parser::ast::Modifiers::is_core_keyword(a)
                || matches!(a.as_str(), "public" | "private" | "protected" | "internal")
        });
        if has_access {
            return;
        }
        // Class definitions warn only at package level, with the bare
        // package namespace name (`LintEvaluator.java:2441`); var /
        // function warnings append the printable parent + `:` (`:1827`,
        // `:1872`).
        if kind == "class" && self.scopes[scope.0].kind != ScopeKind::Package {
            return;
        }
        let printable = if kind == "class" {
            self.scopes[scope.0].package.clone().unwrap_or_default()
        } else if self.scopes[scope.0].kind == ScopeKind::Class {
            let class = self.scopes[scope.0].class_name.clone().unwrap_or_default();
            let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
            if pkg.is_empty() {
                format!("{class}:")
            } else {
                format!("{pkg}:{class}:")
            }
        } else {
            format!(
                "{}:",
                self.scopes[scope.0].package.clone().unwrap_or_default()
            )
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!(
                "{kind} '{name}' will be scoped to the default namespace: {printable} internal.  It will not be visible outside of this package."
            ),
            span,
            severity: Severity::Warning,
            code: AscCode::MissingNamespaceDecl,
        });
    }
}
