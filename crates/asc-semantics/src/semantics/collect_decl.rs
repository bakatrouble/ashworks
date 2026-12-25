//! Semantics: Collection: packages, imports, blocks, classes.

use super::collect_visit::CollectVisitor;
use super::core::{Resolver, Use, UseKind};
use super::import_use::ImportUse;
use super::symbols::{BindingKind, PackageSymbols, ScopeId, ScopeKind, WildcardImport};
use super::util::{is_external_path, qualify};
use ash_asc_parser::ast::{Import, ImportPath, Package, PackageItem, StmtKind, TypeRef};
use ash_asc_parser::lexer::Span;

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
        let name = pkg.name.map_or_default(|n| n.to_string());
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
        self.resolver.imports.push(ImportUse {
            path: import.path,
            dot: import.last_dot,
            span: import.span,
            file,
            scope,
            class_body: self.class_body.clone(),
        });
        match import.path {
            ImportPath::Wildcard(package) => {
                if let Some(imports) = self.resolver.explicit_imports_by_file.get_mut(file) {
                    imports.wildcards.push(package.as_str().to_string());
                }
                self.resolver.scopes[scope.0]
                    .wildcards
                    .push(WildcardImport {
                        package: package.as_str().to_string(),
                        external: is_external_path(import.path),
                    });
            }
            ImportPath::Named(qname) if !qname.package.is_unnamed() => {
                if let Some((home, word)) = import.path.to_string().rsplit_once('.')
                    && let Some(imports) = self.resolver.explicit_imports_by_file.get_mut(file)
                {
                    imports.explicit.insert(word.to_string(), home.to_string());
                }
                self.resolver.bind(
                    scope,
                    qname.local().as_str(),
                    BindingKind::Import {
                        path: import.path.to_string(),
                        external: is_external_path(import.path),
                    },
                    import.span,
                );
            }
            ImportPath::Named(qname) => {
                // `import Foo;` (top-level name).
                self.resolver.bind(
                    scope,
                    qname.local().as_str(),
                    BindingKind::Import {
                        path: import.path.to_string(),
                        external: false,
                    },
                    import.span,
                );
            }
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
        attrs: &ash_asc_parser::ast::Attrs,
        span: Span,
    ) {
        for attr in attrs.words() {
            if ash_asc_parser::ast::Modifiers::is_core_keyword(attr) {
                continue;
            }
            self.uses.push(Use {
                path: attr.as_str().to_string(),
                span,
                scope,
                kind: UseKind::Qualifier,
                receiver: None,
                node: None,
                file,
            });
        }
    }

    /// Class-level `[Event(type="...")]` deps (extracted from
    /// `collect_class` for complexity).
    /// Dotted QName for a written type name in `scope`: qualified forms
    /// pass through (colon-folded), short names resolve through the
    /// import binding in scope, then the same-package rule.
    pub(crate) fn resolve_qname(&self, scope: ScopeId, ty: &TypeRef) -> String {
        if ty.is_dotted() || ty.has_qualified() {
            return ty.head_dotted();
        }
        let written = ty.head();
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
