//! Analysis-side namespace resolution.
//!
//! The reference behaviour living here is
//! `FlowAnalyzer.evaluate(QualifiedIdentifierNode)`
//!   (`FlowAnalyzer.java:225-370`) resolves the qualifier of `ns::name`
//!   on the analysis side (the emitter's `ns_qualifier_mn` only builds
//!   the multiname). A user namespace that resolves nowhere is the
//!   reference `kError_UndefinedNamespace` (`ErrorConstants.java:260`).

use super::core::{Resolver, Use, UseKind};
use super::deps::DefinitionCatalog;
use super::symbols::{Diagnostic, ScopeId, Severity};
use asc_parser::ast::{ExprKind, Qualified};
use asc_parser::diag::AscCode;
use asc_parser::lexer::Span;

impl Resolver {
    /// Collect the qualifier of `ns::name` / `ns::[expr]` as an
    /// analysis-side namespace use, mirroring
    /// `FlowAnalyzer.evaluate(QualifiedIdentifierNode)`
    /// (`FlowAnalyzer.java:225-370`). Deferred to the check phase because
    /// cross-unit namespace definitions are not known during collection.
    pub(crate) fn collect_qualified(&mut self, file: usize, scope: ScopeId, q: &Qualified) {
        if let Some(qual) = &q.qualifier {
            if let ExprKind::Ident(name) = &qual.kind {
                self.uses.push(Use {
                    path: name.clone(),
                    span: qual.span,
                    scope,
                    kind: UseKind::NamespaceQualifier,
                    receiver: None,
                    file,
                });
            } else {
                self.collect_expr(file, scope, qual);
            }
        }
        if let Some(computed) = &q.computed {
            self.collect_expr(file, scope, computed);
        }
    }

    /// Emit the invalid-context diagnostics that
    /// `FlowAnalyzer.computeNamespaces` raises when the private/protected
    /// namespace stacks are empty (`FlowAnalyzer.java:3084-3127`). The
    /// parser's `checkAttribute` (`Parser.java:4913-4938`) reports the
    /// same errors for definition attributes, so this is used only for
    /// analysis-side qualifiers that bypass the parser's block check.
    pub(crate) fn check_invalid_access_ns(
        &mut self,
        name: &str,
        span: Span,
        file: usize,
        in_class: bool,
    ) {
        if in_class {
            return;
        }
        let message = match name {
            "private" => "The private attribute may be used only on class property definitions.",
            "protected" => {
                "The protected attribute can only be used on class property definitions."
            }
            _ => return,
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: message.to_string(),
            span,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
    }

    /// Analysis-side resolution of the qualifier in `ns::name`
    /// (`FlowAnalyzer.evaluate(QualifiedIdentifierNode)`,
    /// `FlowAnalyzer.java:225-370`). Keyword namespaces resolve to the
    /// corresponding compile-time namespace; `private`/`protected`
    /// outside a class raise `kError_InvalidPrivate` /
    /// `kError_InvalidProtected` (`FlowAnalyzer.java:271-295`). A user
    /// namespace resolves through scope bindings, the namespace tables,
    /// external prefixes, or the driver catalog. When it resolves nowhere
    /// the reference builds no reference value and returns silently
    /// (`FlowAnalyzer.java:328-336`); the narrow `kError_UndefinedNamespace`
    /// arm (`:341`) is only for a qualifier that is neither a member
    /// expression nor a string literal, a shape this grammar does not
    /// produce — so an unresolved `Ident` qualifier stays silent.
    pub(crate) fn check_namespace_qualifier(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
    ) {
        let name = &use_.path;
        match name.as_str() {
            "internal" | "public" => return,
            "private" | "protected" => {
                let in_class = self.enclosing_class(use_.scope).is_some();
                self.check_invalid_access_ns(name, use_.span, use_.file, in_class);
                return;
            }
            _ => {}
        }
        // User namespace qualifier: the reference builds a reference value
        // carrying the namespace when it resolves, and returns silently
        // when it does not (`FlowAnalyzer.java:328-336`). Either way an
        // identifier qualifier raises no analysis diagnostic — the
        // `Undefined namespace.` arm (`:341`) is for a qualifier that is
        // neither a member expression nor a string literal, a shape this
        // grammar does not produce. The `n`-kind dependency edge is still
        // recorded by [`Self::collect_qualified`].
        let _ = catalog;
    }
}
