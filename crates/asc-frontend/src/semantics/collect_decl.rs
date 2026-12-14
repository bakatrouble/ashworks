//! Semantics: Collection: packages, imports, blocks, classes.

use super::core::{ClassCtx, ImportUse, Resolver, Use, UseKind, is_external, split_dotted};
use super::symbols::{BindingKind, ItemInfo, PackageSymbols, ScopeId, ScopeKind, WildcardImport};
use super::util::{accessor_name, is_keyword_attr, qualify};
use crate::ast::{ClassDef, Import, Package, PackageItem, Stmt};
use crate::lexer::Span;
use std::collections::HashMap;

impl Resolver {
    // ---------- collection ----------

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

    pub(crate) fn collect_package(&mut self, file: usize, file_scope: ScopeId, pkg: &Package) {
        let name = pkg.name.clone().unwrap_or_default();
        self.packages
            .entry(name.clone())
            .or_insert_with(|| PackageSymbols {
                name: name.clone(),
                ..Default::default()
            });
        let pkg_scope = self.push_scope(ScopeKind::Package, file_scope, Some(name.clone()));
        // Mirror package member names into the file scope so script-level
        // code (`Test.run()`) sees them.
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match stmt.as_ref() {
                Stmt::Class(c) => {
                    self.bind(
                        file_scope,
                        &c.name,
                        BindingKind::Class,
                        c.name_span.unwrap_or(c.span),
                    );
                }
                Stmt::Interface(i) => {
                    self.bind(
                        file_scope,
                        &i.name,
                        BindingKind::Interface,
                        i.name_span.unwrap_or(i.span),
                    );
                }
                Stmt::NamespaceDef {
                    name,
                    name_span,
                    span,
                    ..
                } => {
                    self.bind(
                        file_scope,
                        name,
                        BindingKind::Namespace,
                        name_span.unwrap_or(*span),
                    );
                }
                _ => {}
            }
        }
        for item in &pkg.items {
            match item {
                PackageItem::Import(import) => {
                    self.collect_import(file, pkg_scope, import);
                }
                PackageItem::Stmt(stmt) => self.collect_stmt(file, pkg_scope, stmt),
            }
        }
        let _ = name;
    }

    pub(crate) fn collect_import(&mut self, file: usize, scope: ScopeId, import: &Import) {
        let wildcard = import.path.ends_with(".*");
        self.imports.push(ImportUse {
            path: import.path.clone(),
            wildcard,
            dot: import.last_dot,
            span: import.span,
            file,
        });
        if wildcard {
            let package = import.path.trim_end_matches(".*").to_string();
            self.scopes[scope.0].wildcards.push(WildcardImport {
                package,
                external: is_external(&import.path),
            });
        } else if let Some((_, last)) = split_dotted(&import.path) {
            self.bind(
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
            self.bind(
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

    pub(crate) fn collect_block(&mut self, file: usize, scope: ScopeId, stmts: &[Stmt]) {
        for stmt in stmts {
            self.collect_stmt(file, scope, stmt);
        }
    }

    /// Class-level `[Event(type="...")]` deps (extracted from
    /// `collect_class` for complexity).
    fn collect_event_metadata(&mut self, file: usize, scope: ScopeId, c: &ClassDef) {
        self.collect_def_namespaces(file, scope, &c.attrs, c.span);
        // Java `SyntaxTreeEvaluator.processEventMetaData`
        // (SyntaxTreeEvaluator.java:488-495): a class-level
        // `[Event(type="…")]` adds `NameFormatter.toMultiName(type)`
        // to `unit.expressions`; bare types stay MultiNames that
        // `CULinkable` drops, qualified types are QName edges.
        for meta in &c.metadata {
            if meta.id != "Event" {
                continue;
            }
            if let Some(item) = meta
                .items
                .iter()
                .find(|item| item.key.as_deref() == Some("type"))
                && (item.value.contains('.') || item.value.contains(':'))
            {
                self.uses.push(Use {
                    path: item.value.clone(),
                    span: meta.span,
                    scope,
                    kind: UseKind::QualifiedLoad,
                    receiver: None,
                    file,
                });
            }
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "single-pass class collection mirroring the reference scope walk"
    )]
    pub(crate) fn collect_class(&mut self, file: usize, scope: ScopeId, c: &ClassDef) {
        let target = self.hoist_scope(scope);
        self.check_dup_class(file, target, &c.name, c.name_span.unwrap_or(c.span));
        self.bind(
            target,
            &c.name,
            BindingKind::Class,
            c.name_span.unwrap_or(c.span),
        );
        self.collect_event_metadata(file, scope, c);
        self.enclosing.push(ClassCtx {
            name: c.name.clone(),
        });
        if let Some(base) = &c.base {
            self.collect_type(file, scope, base, UseKind::Base);
        }
        for i in &c.interfaces {
            self.collect_type(file, scope, i, UseKind::Base);
        }
        let class_scope = self.push_scope(ScopeKind::Class, scope, None);
        self.scopes[class_scope.0].class_name = Some(c.name.clone());
        // Member names first (so method bodies see later fields).
        for m in &c.members {
            match m {
                Stmt::Var(v) => {
                    for b in &v.bindings {
                        self.check_conflict_var(file, class_scope, &b.name, b.span);
                        let kind = if v.is_const {
                            BindingKind::Const
                        } else {
                            BindingKind::Var
                        };
                        self.bind(class_scope, &b.name, kind, b.span);
                    }
                }
                Stmt::Function(f) => {
                    if let Some(name) = accessor_name(f) {
                        self.bind(
                            class_scope,
                            &name,
                            BindingKind::Function,
                            f.name_span.unwrap_or(f.span),
                        );
                    }
                }
                Stmt::Class(nested) => {
                    self.bind(
                        class_scope,
                        &nested.name,
                        BindingKind::Class,
                        nested.name_span.unwrap_or(nested.span),
                    );
                }
                Stmt::Interface(nested) => {
                    self.bind(
                        class_scope,
                        &nested.name,
                        BindingKind::Interface,
                        nested.name_span.unwrap_or(nested.span),
                    );
                }
                Stmt::NamespaceDef {
                    name,
                    name_span,
                    span,
                    ..
                } => {
                    self.bind(
                        class_scope,
                        name,
                        BindingKind::Namespace,
                        name_span.unwrap_or(*span),
                    );
                }
                _ => {}
            }
        }
        if let Some(pkg) = self.scopes[scope.0].package.clone() {
            let mut members = HashMap::new();
            for m in &c.members {
                match m {
                    Stmt::Var(v) => {
                        for b in &v.bindings {
                            members.insert(b.name.clone(), v.span);
                        }
                    }
                    Stmt::Function(f) => {
                        if let Some(name) = accessor_name(f) {
                            members.insert(name, f.span);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(symbols) = self.packages.get_mut(&pkg) {
                symbols.classes.insert(
                    c.name.clone(),
                    ItemInfo {
                        fqname: qualify(Some(&pkg), &c.name),
                        file,
                        base: c.base.as_ref().map(crate::ast::TypeExpression::qualified),
                        interfaces: c
                            .interfaces
                            .iter()
                            .map(crate::ast::TypeExpression::qualified)
                            .collect(),
                        bases: Vec::new(),
                        members,
                        is_namespace: false,
                        is_dynamic: c.attrs.iter().any(|a| a == "dynamic"),
                        span: c.span,
                    },
                );
            }
        }
        // Bodies.
        for m in &c.members {
            self.collect_stmt(file, class_scope, m);
        }
        self.enclosing.pop();
        // Getter/setter type agreement (reference `kError_AccessorTypesMustMatch`).
        self.check_class_accessors(file, &c.members);
    }
}
