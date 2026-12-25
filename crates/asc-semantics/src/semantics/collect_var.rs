//! Semantics: collection: var/namespace declarations (split from
//! `collect_stmt.rs` for the line cap; visitor port).
use super::collect_visit::CollectVisitor;
use super::core::UseKind;
use super::symbols::{BindingKind, ItemInfo, ScopeKind};
use super::util::{qualify, stmt_span};
use ash_asc_parser::ast::{Expr, ExprKind, Stmt, VarDef};
use ash_asc_parser::lexer::Span;
use std::collections::{HashMap, HashSet};

impl CollectVisitor<'_> {
    /// `var`/`const` bindings. `from_for_init` marks `for (var i …)` /
    /// `for (var k in …)`: they bind but never warn as duplicates themselves
    /// (Java `LintEvaluator` warns on a repeated initializer; not mirrored).
    pub(crate) fn collect_var(&mut self, v: &VarDef, from_for_init: bool) {
        let file = self.file;
        let scope = self.scope;
        let target = self.resolver.hoist_scope(scope);
        let mut seen_here = HashSet::new();
        self.resolver
            .collect_def_namespaces(file, scope, &v.attrs, v.span);
        // Var attribute shapes (`FlowAnalyzer.java:3036-3049`,
        // `:3192-3203`); class vars defer to the inherit pass.
        let at_class = self.resolver.scopes[target.0].kind == ScopeKind::Class;
        if !from_for_init && !at_class {
            let bind_spans: Vec<Span> = v.bindings.iter().map(|b| b.span).collect();
            let last_span = bind_spans.last().copied().unwrap_or(v.span);
            self.resolver
                .check_var_attr_shapes(file, &v.attrs, last_span, &bind_spans);
        }
        for b in &v.bindings {
            // `LintEvaluator.evaluate(VariableBindingNode)` warns in
            // source order: no-type (1009, `:1785-1786`) before
            // missing-namespace (1085, `:1828`); untyped binds warn
            // everywhere incl. `for`/`for each` headers.
            if b.ty.is_none() {
                self.resolver.warn_missing_type(file, b.span, &b.name);
            }
            self.resolver
                .warn_missing_namespace_decl(file, target, "var", &b.name, &v.attrs, b.span);
            // Same-statement repeats (`var d, d`) warn directly; repeats
            // of an earlier statement warn via the scope check (package
            // level: the reference's conflict error instead).
            if !from_for_init {
                let at_package = self.resolver.scopes[target.0].kind == ScopeKind::Package;
                if at_package {
                    self.resolver
                        .check_conflict_var(file, target, b.name, b.span, false);
                } else if seen_here.insert(b.name.to_string()) {
                    self.resolver
                        .check_dup_var(file, target, b.name, b.span, b.id);
                } else {
                    self.resolver.warn_duplicate_variable(file, b.span);
                }
            }
            let kind = if v.is_const {
                BindingKind::Const
            } else {
                BindingKind::Var
            };
            // Static class members live in the static map only, so an
            // instance accessor of the same name does not collide.
            let is_static = self.resolver.scopes[target.0].kind == ScopeKind::Class
                && v.attrs.has_modifier(ash_asc_parser::ast::Modifiers::STATIC);
            self.resolver
                .bind_node_kind(target, &b.name, kind, b.span, b.id, is_static);
            self.resolver
                .record_decl(file, target, b.name, b.ty.as_ref());
            if self.resolver.scopes[scope.0].kind == ScopeKind::Package
                && let Some(pkg) = self.resolver.scopes[scope.0].package.clone()
                && let Some(symbols) = self.resolver.packages.get_mut(&pkg)
            {
                symbols.variables.insert(b.name.to_string(), v.id);
            }
            if let Some(ty) = &b.ty {
                self.resolver.collect_type(file, scope, ty, UseKind::Type);
            }
            if let Some(init) = &b.init {
                if v.is_const && matches!(init.kind, ExprKind::Null) {
                    self.resolver.note_const_null_decl(file, target, b, init);
                }
                self.collect_expr(init);
                // Class-member initializers evaluate twice in the
                // reference (`ConstantEvaluator.java:2636` + `:3611`):
                // record the initializer node for finish-time
                // duplication grouped by the enclosing `var` statement
                // node. Locals skip it (`:2627-2629`). Unnumbered
                // (synthetic) nodes are never keyed: `add_source`
                // numbers every program it collects.
                if self.resolver.scopes[target.0].kind == ScopeKind::Class
                    && init.id != ash_asc_parser::ast::UNNUMBERED_NODE
                    && v.id != ash_asc_parser::ast::UNNUMBERED_NODE
                {
                    self.resolver
                        .member_init_ranges
                        .push(super::dup_init::MemberInitRange {
                            file,
                            stmt: v.id,
                            init: init.id,
                        });
                }
                if let Some(ty) = &b.ty {
                    let at_class = self.resolver.scopes[target.0].kind == ScopeKind::Class;
                    self.resolver
                        .check_implicit_coercion(file, ty, init, at_class);
                }
                // `var w = new Widget();` narrows `w` when absent/`*`.
                let inferred = self.resolver.infer_value_type(scope, init);
                self.resolver.narrow_flow(scope, b.name, inferred);
            }
        }
    }

    /// Function declarations: bindings, params, body.
    /// `namespace` definitions: bind plus table entry.
    pub(crate) fn collect_namespace(
        &mut self,
        stmt: &Stmt,
        name: &str,
        name_span: Option<Span>,
        value: Option<&Expr>,
    ) {
        let file = self.file;
        let scope = self.scope;
        let target = self.resolver.hoist_scope(scope);
        let name_span = name_span.unwrap_or_else(|| stmt_span(stmt));
        self.resolver
            .check_dup_namespace_def(file, target, name, name_span);
        self.resolver
            .bind(target, name, BindingKind::Namespace, name_span);
        // Record the namespace URI for source trait matching: a
        // literal string value, else the qualified-name default
        // (`package:name`, or the bare name in the default package).
        {
            let mut pkg_scope = scope;
            let package = loop {
                if let Some(pkg) = self.resolver.scopes[pkg_scope.0].package.clone() {
                    break pkg;
                }
                match self.resolver.scopes[pkg_scope.0].parent {
                    Some(parent) => pkg_scope = parent,
                    None => break String::new(),
                }
            };
            let uri = match value.map(|v| &super::coerce_infer::unwrapped(v).kind) {
                Some(ExprKind::Str(text)) => Some(text.clone()),
                Some(_) => None,
                None => Some(if package.is_empty() {
                    name.to_string()
                } else {
                    format!("{package}:{name}")
                }),
            };
            if let Some(uri) = uri {
                self.resolver
                    .namespace_uris
                    .insert((package.clone(), name.to_string()), uri.clone());
                if self.resolver.namespace_uris_by_file.len() <= file {
                    self.resolver
                        .namespace_uris_by_file
                        .resize_with(file + 1, HashMap::new);
                }
                self.resolver.namespace_uris_by_file[file].insert((package, name.to_string()), uri);
            }
        }
        if let Some(pkg) = self.resolver.scopes[scope.0].package.clone()
            && let Some(symbols) = self.resolver.packages.get_mut(&pkg)
        {
            symbols.namespaces.insert(
                name.to_owned(),
                ItemInfo {
                    fqname: qualify(Some(&pkg), name),
                    file,
                    base: None,
                    interfaces: Vec::new(),
                    bases: Vec::new(),
                    members: HashMap::new(),
                    member_details: Vec::new(),
                    is_namespace: true,
                    is_dynamic: false,
                    is_final: false,
                    span: stmt_span(stmt),
                    node: stmt.id,
                },
            );
        }
        if let Some(v) = value {
            self.collect_expr(v);
        }
    }
}
