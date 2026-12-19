//! Semantics: Collection: packages, imports, blocks, classes.

use super::collect_visit::CollectVisitor;
use super::core::{ClassCtx, ImportUse, Resolver, Use, UseKind, is_external};
use super::inherit_provider::{ClassFuncBinding, ClassVarBinding, ClassVarRec, member_details_of};
use super::symbols::{BindingKind, ItemInfo, PackageSymbols, ScopeId, ScopeKind, WildcardImport};
use super::util::{accessor_name, is_keyword_attr, qualify};
use crate::typed::MemberDetail;
use asc_parser::ast::{ClassDef, Import, Package, PackageItem, Stmt, StmtKind, TypeExpression};
use asc_parser::lexer::Span;
use flex_ids::QName;
use std::collections::HashMap;

impl CollectVisitor<'_> {
    // ---------- collection ----------

    /// Namespace qualifiers on a definition (`nsA function f`, `nsP var
    /// x`). The reference records these as namespace (`n`-kind) dependency
    /// edges on the defining script — like `use namespace` directives and
    /// `ns::` qualifier uses — so each non-keyword attribute records a
    /// qualifier use and lets resolution decide (sibling namespaces hit
    /// the catalog; unknown names stay unresolved warnings, same as
    /// expression qualifiers).
    pub(crate) fn collect_package(&mut self, pkg: &Package) {
        let file = self.file;
        let file_scope = self.scope;
        let name = pkg.name.clone().unwrap_or_default();
        self.resolver
            .packages
            .entry(name.clone())
            .or_insert_with(|| PackageSymbols {
                name: name.clone(),
                ..Default::default()
            });
        let pkg_scope =
            self.resolver
                .push_scope(ScopeKind::Package, file_scope, Some(name.clone()), file);
        // Mirror package member names into the file scope so script-level
        // code (`Test.run()`) sees them.
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.kind {
                StmtKind::Class(c) => {
                    self.resolver.bind(
                        file_scope,
                        &c.name,
                        BindingKind::Class,
                        c.name_span.unwrap_or(c.span),
                    );
                }
                StmtKind::Interface(i) => {
                    self.resolver.bind(
                        file_scope,
                        &i.name,
                        BindingKind::Interface,
                        i.name_span.unwrap_or(i.span),
                    );
                }
                StmtKind::NamespaceDef {
                    name,
                    name_span,
                    span,
                    ..
                } => {
                    self.resolver.bind(
                        file_scope,
                        name,
                        BindingKind::Namespace,
                        name_span.unwrap_or(*span),
                    );
                }
                _ => {}
            }
        }
        let saved_scope = self.scope;
        self.scope = pkg_scope;
        for item in &pkg.items {
            match item {
                PackageItem::Import(import) => {
                    self.collect_import(import);
                }
                PackageItem::Stmt(stmt) => self.collect_stmt(stmt),
            }
        }
        self.scope = saved_scope;
    }

    pub(crate) fn collect_import(&mut self, import: &Import) {
        let file = self.file;
        let scope = self.scope;
        let wildcard = import.path.ends_with(".*");
        self.resolver.imports.push(ImportUse {
            path: import.path.clone(),
            wildcard,
            dot: import.last_dot,
            span: import.span,
            file,
        });
        if wildcard {
            let package = import.path.trim_end_matches(".*").to_string();
            self.resolver.scopes[scope.0]
                .wildcards
                .push(WildcardImport {
                    package,
                    external: is_external(&import.path),
                });
        } else if let Some(qname) = QName::try_parse_dotted(&import.path) {
            let last = qname.local().as_str();
            self.resolver.bind(
                scope,
                last,
                BindingKind::Import {
                    path: import.path.clone(),
                    external: is_external(&import.path),
                },
                import.span,
            );
        } else {
            // `import Foo;` (top-level name).
            self.resolver.bind(
                scope,
                &import.path,
                BindingKind::Import {
                    path: import.path.clone(),
                    external: false,
                },
                import.span,
            );
        }
    }
}

impl Resolver {
    /// Namespace qualifiers on a definition (`nsA function f`, `nsP var
    /// x`). The reference records these as namespace (`n`-kind) dependency
    /// edges on the defining script — like `use namespace` directives and
    /// `ns::` qualifier uses — so each non-keyword attribute records a
    /// qualifier use and lets resolution decide (sibling namespaces hit
    /// the catalog; unknown names stay unresolved warnings, same as
    /// expression qualifiers).
    pub(crate) fn collect_def_namespaces(
        &mut self,
        file: usize,
        scope: ScopeId,
        attrs: &[String],
        span: Span,
    ) {
        for attr in attrs {
            if is_keyword_attr(attr) {
                continue;
            }
            self.uses.push(Use {
                path: attr.clone(),
                span,
                scope,
                kind: UseKind::Qualifier,
                receiver: None,
                file,
            });
        }
    }

    /// Class-level `[Event(type="...")]` deps (extracted from
    /// `collect_class` for complexity).

    /// Dotted QName for a written type name in `scope`: qualified forms
    /// pass through (colon-folded), short names resolve through the
    /// import binding in scope, then the same-package rule.
    pub(crate) fn resolve_qname(&self, scope: ScopeId, ty: &TypeExpression) -> String {
        let written = ty.base.clone();
        if written.contains('.') || written.contains(':') {
            return written.replace(':', ".");
        }
        if let Some((bscope, kind)) = self.binding_scope_of(scope, &written) {
            match kind {
                BindingKind::Import { path, .. } => return path.replace(':', "."),
                BindingKind::Class | BindingKind::Interface | BindingKind::Namespace => {
                    let pkg = self.scopes[bscope.0].package.clone().unwrap_or_default();
                    return qualify(Some(&pkg), &written);
                }
                _ => {}
            }
        }
        let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        qualify(Some(&pkg), &written)
    }
}
