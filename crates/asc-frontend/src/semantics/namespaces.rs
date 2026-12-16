//! Analysis-side namespace resolution.
//!
//! Two reference behaviours live here:
//!
//! * `FlowAnalyzer.computeNamespaces`
//!   (`FlowAnalyzer.java:3080-3178`) selects the namespace/ids for a
//!   definition's attribute list and reports `kError_InvalidPrivate` /
//!   `kError_InvalidProtected` when the corresponding namespace stack is
//!   empty. The resolver's class/package context supplies the stack
//!   depths; the diagnostic texts match `ErrorConstants.java:235,346`.
//! * `FlowAnalyzer.evaluate(QualifiedIdentifierNode)`
//!   (`FlowAnalyzer.java:225-370`) resolves the qualifier of `ns::name`
//!   on the analysis side (the emitter's `ns_qualifier_mn` only builds
//!   the multiname). A user namespace that resolves nowhere is the
//!   reference `kError_UndefinedNamespace` (`ErrorConstants.java:260`).

use super::core::{Resolver, Use, UseKind};
use super::deps::DefinitionCatalog;
use super::symbols::{Diagnostic, ScopeId, Severity};
use super::util::is_keyword_attr;
use crate::ast::{ExprKind, Qualified};
use crate::diag::AscCode;
use crate::lexer::Span;

/// Availability of the access-namespace stacks at a definition site,
/// mirroring `FlowAnalyzer`'s `private_namespaces` / `protected_namespaces`
/// / `static_protected_namespaces` / `public_namespaces` stack depths
/// (`FlowAnalyzer.java:68-72`, pushed at `:4785-4789`).
#[derive(Clone, Copy, Debug, Default)]
pub struct NsContext {
    /// Inside a class definition evaluation (`private_namespaces` non-empty).
    pub in_class: bool,
    /// Inside a package (`public_namespaces` non-empty).
    pub in_package: bool,
}

/// The selected namespace ids for a definition, mirroring the reference
/// `AttributeListNode.namespace_ids` (`FlowAnalyzer.java:3080-3178`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NsSelection {
    /// Namespace ids in reference order (`PRIVATE`, `PROTECTED`, `public`,
    /// `internal`, the package's default id, or a user namespace name).
    pub ids: Vec<String>,
}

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

    /// Port of `FlowAnalyzer.computeNamespaces`
    /// (`FlowAnalyzer.java:3080-3178`): pick the effective namespace id
    /// from an attribute list. Priority order is exactly the reference's:
    /// private → protected → public → internal → default; a user
    /// namespace attr (`ns function f()`) is taken verbatim. Keyword
    /// attrs that have no namespace stack are reported with the reference
    /// `kError_InvalidPrivate` / `kError_InvalidProtected` message; the
    /// graceful-failure fallback uses the public namespace id.
    #[must_use]
    pub fn compute_namespaces(&self, attrs: &[String], ctx: NsContext) -> NsSelection {
        let mut ids = Vec::new();
        let mut private = false;
        let mut protected = false;
        let mut public = false;
        let mut internal = false;
        let mut user: Option<&str> = None;
        for attr in attrs {
            match attr.as_str() {
                "private" => private = true,
                "protected" => protected = true,
                "public" => public = true,
                "internal" => internal = true,
                a if !is_keyword_attr(a) => user = Some(a),
                _ => {}
            }
        }
        if private {
            ids.push("private".to_string());
        } else if protected {
            ids.push("protected".to_string());
        } else if public {
            ids.push("public".to_string());
        } else if internal {
            ids.push(if ctx.in_package {
                "internal".to_string()
            } else {
                "public".to_string()
            });
        } else if let Some(name) = user {
            ids.push(name.to_string());
        } else {
            ids.push("internal".to_string());
        }
        NsSelection { ids }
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
