//! Semantics: Collection: packages, imports, blocks, classes.

use super::core::{ClassCtx, ImportUse, Resolver, Use, UseKind, is_external};
use super::inherit_provider::{ClassFuncBinding, ClassVarBinding, ClassVarRec, member_details_of};
use super::symbols::{BindingKind, ItemInfo, PackageSymbols, ScopeId, ScopeKind, WildcardImport};
use super::util::{accessor_name, is_keyword_attr, qualify};
use crate::typed::MemberDetail;
use asc_parser::ast::{ClassDef, Import, Package, PackageItem, Stmt, StmtKind, TypeExpression};
use asc_parser::lexer::Span;
use flex_ids::QName;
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
        let pkg_scope = self.push_scope(ScopeKind::Package, file_scope, Some(name.clone()), file);
        // Mirror package member names into the file scope so script-level
        // code (`Test.run()`) sees them.
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.kind {
                StmtKind::Class(c) => {
                    self.bind(
                        file_scope,
                        &c.name,
                        BindingKind::Class,
                        c.name_span.unwrap_or(c.span),
                    );
                }
                StmtKind::Interface(i) => {
                    self.bind(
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
        } else if let Some(qname) = QName::try_parse_dotted(&import.path) {
            let last = qname.local().as_str();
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

    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "single-pass class collection mirroring the reference scope walk; member-loop branches share the collected bindings"
    )]
    pub(crate) fn collect_class(&mut self, file: usize, scope: ScopeId, c: &ClassDef) {
        let target = self.hoist_scope(scope);
        self.warn_missing_namespace_decl(
            file,
            target,
            "class",
            &c.name,
            &c.attrs,
            c.name_span.unwrap_or(c.span),
        );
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
        let class_scope = self.push_scope(ScopeKind::Class, scope, None, file);
        self.scopes[class_scope.0].class_name = Some(c.name.clone());
        let package = self.scopes[scope.0].package.clone().unwrap_or_default();
        let colon_qname = if package.is_empty() {
            c.name.clone()
        } else {
            format!("{package}:{}", c.name)
        };
        let mut member_details: Vec<MemberDetail> = Vec::new();
        let mut own_members: Vec<(u32, MemberDetail)> = Vec::new();
        let mut class_var_bindings: Vec<ClassVarBinding> = Vec::new();
        let mut class_func_bindings: Vec<ClassFuncBinding> = Vec::new();
        // Member names first (so method bodies see later fields).
        // Namespace URIs snapshot for this file (record-time
        // user-namespace normalization).
        let file_uris = self
            .namespace_uris_by_file
            .get(file)
            .cloned()
            .unwrap_or_default();
        for (index, m) in c.members.iter().enumerate() {
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            for detail in member_details_of(m, &package, &colon_qname, &file_uris) {
                own_members.push((index, detail.clone()));
                member_details.push(detail);
            }
            if let StmtKind::Var(v) = &m.kind {
                for b in &v.bindings {
                    class_var_bindings.push(ClassVarBinding {
                        name: b.name.clone(),
                        span: b.span,
                        attrs: v.attrs.clone(),
                        is_static: v.attrs.iter().any(|a| a == "static"),
                        index,
                    });
                }
            }
            if let StmtKind::Function(f) = &m.kind
                && let Some(name) = accessor_name(f)
            {
                let name_span = f.name_span.unwrap_or(f.span);
                // Accessor-pair span (`ConstantEvaluator.java:2709-2711`):
                // getter result type / setter parameter type, else the
                // signature position (`no_return_span`).
                let pair_span = if f.is_getter {
                    f.sig
                        .return_type
                        .as_ref()
                        .map_or_else(|| f.sig.no_return_span.unwrap_or(name_span), |t| t.span)
                } else if f.is_setter {
                    f.sig
                        .params
                        .first()
                        .and_then(|p| p.ty.as_ref())
                        .map_or_else(|| f.sig.no_return_span.unwrap_or(name_span), |t| t.span)
                } else {
                    name_span
                };
                class_func_bindings.push(ClassFuncBinding {
                    is_ctor: name == c.name,
                    name,
                    span: name_span,
                    attrs: f.attrs.clone(),
                    is_getter: f.is_getter,
                    is_setter: f.is_setter,
                    is_static: f.attrs.iter().any(|a| a == "static"),
                    index,
                    param_types: super::inherit_provider::sig_param_types(&f.sig.params),
                    value_type: f
                        .sig
                        .return_type
                        .as_ref()
                        .map(asc_parser::ast::TypeExpression::qualified),
                    pair_span,
                });
            }
            self.bind_class_member(file, class_scope, m);
        }
        if let Some(pkg) = self.scopes[scope.0].package.clone() {
            let mut members = HashMap::new();
            for m in &c.members {
                match &m.kind {
                    StmtKind::Var(v) => {
                        for b in &v.bindings {
                            members.insert(b.name.clone(), v.span);
                        }
                    }
                    StmtKind::Function(f) => {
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
                        base: c
                            .base
                            .as_ref()
                            .map(asc_parser::ast::TypeExpression::qualified),
                        interfaces: c
                            .interfaces
                            .iter()
                            .map(asc_parser::ast::TypeExpression::qualified)
                            .collect(),
                        bases: Vec::new(),
                        members,
                        member_details: member_details.clone(),
                        is_namespace: false,
                        is_dynamic: c.attrs.iter().any(|a| a == "dynamic"),
                        is_final: c.attrs.iter().any(|a| a == "final"),
                        span: c.span,
                    },
                );
            }
        }
        self.class_vars.push(ClassVarRec {
            file,
            name: c.name.clone(),
            package: package.clone(),
            base: c.base.as_ref().map(|b| self.resolve_qname(scope, b)),
            base_span: c.base.as_ref().map(|b| b.span),
            is_final: c.attrs.iter().any(|a| a == "final"),
            interfaces: c
                .interfaces
                .iter()
                .map(|i| self.resolve_qname(scope, i))
                .collect(),
            vars: class_var_bindings,
            funcs: class_func_bindings,
            own_members,
        });
        // Bodies. Definition members collect in the class scope;
        // bare statements directly in the class body (expression
        // statements, blocks, control flow) collect in the
        // enclosing scope: the reference evaluates them outside
        // the instance frame, so class members are invisible there
        // (`FlowAnalyzer` class-definition element evaluation;
        // reference-verified for Script top-level statements and
        // plain-AS class-body statements alike).
        for m in &c.members {
            let target_scope = match m.kind {
                StmtKind::Var(_)
                | StmtKind::Function(_)
                | StmtKind::Class(_)
                | StmtKind::Interface(_)
                | StmtKind::NamespaceDef { .. } => class_scope,
                _ => scope,
            };
            self.collect_stmt(file, target_scope, m);
        }
        self.enclosing.pop();
        // Getter/setter type agreement (reference `kError_AccessorTypesMustMatch`).
        self.check_class_accessors(file, &c.members);
    }
}
