//! Semantics: Scope machinery: push, bind, narrow, look up.

use super::core::{Resolver, Use, UseKind};
use super::deps::DefinitionCatalog;
use super::symbols::{Binding, BindingKind, Diagnostic, Scope, ScopeId, ScopeKind, Severity};
use super::util::{after_dot, package_has};
use crate::type_lattice::short_name;
use crate::typed::{ClassCatalog, ClassView};
use ash_asc_parser::ast::{
    AssignOp, Expr, ExprKind, Selector, SelectorKind, TypeRef, UNNUMBERED_NODE,
};
use ash_asc_parser::{NodeId, diag::AscCode, lexer::Span};
use std::collections::HashMap;

impl Resolver {
    // ---------- scopes ----------

    pub(crate) fn push_scope(
        &mut self,
        kind: ScopeKind,
        parent: ScopeId,
        package: Option<String>,
        file: usize,
    ) -> ScopeId {
        let package = package.or_else(|| self.scopes[parent.0].package.clone());
        let id = ScopeId(self.scopes.len());
        self.scopes.push(Scope {
            kind,
            parent: Some(parent),
            file: Some(file),
            package,
            names: HashMap::new(),
            wildcards: Vec::new(),
            class_name: None,
        });
        id
    }

    /// Nearest enclosing file scope (implicit sloppy-mode globals live
    /// there); falls back to the global scope.
    pub(crate) fn file_scope_of(&self, mut scope: ScopeId) -> ScopeId {
        loop {
            if self.scopes[scope.0].kind == ScopeKind::File {
                return scope;
            }
            if let Some(parent) = self.scopes[scope.0].parent {
                scope = parent;
            } else {
                return scope;
            }
        }
    }

    /// Nearest scope that bindings hoist to (past `with` only — blocks
    /// introduce no scope, mirroring function-scoped `var`).
    pub(crate) fn hoist_scope(&self, mut scope: ScopeId) -> ScopeId {
        while self.scopes[scope.0].kind == ScopeKind::With {
            if let Some(parent) = self.scopes[scope.0].parent {
                scope = parent;
            } else {
                break;
            }
        }
        scope
    }

    pub(crate) fn bind(&mut self, scope: ScopeId, name: &str, kind: BindingKind, span: Span) {
        self.bind_node(scope, name, kind, span, UNNUMBERED_NODE);
    }

    /// [`Self::bind`] with the declaring node's identity.
    pub(crate) fn bind_node(
        &mut self,
        scope: ScopeId,
        name: &str,
        kind: BindingKind,
        span: Span,
        node: NodeId,
    ) {
        self.scopes[scope.0]
            .names
            .insert(name.to_string(), Binding { kind, span, node });
    }

    /// Record a declared type for a `var`/`const`/`param`/`catch` binding.
    /// A declaration resets the flow type: annotations always win over
    /// narrowing. `None` (or `*`) records `*`.
    pub(crate) fn record_decl(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: ash_ids::Symbol,
        ty: Option<&TypeRef>,
    ) {
        let printed = match ty {
            Some(t) => t.clone(),
            None => ash_asc_parser::ast::TypeRef::any(Span::default()),
        };
        let key = (scope, name);
        if !self.decl_types.contains_key(&key) {
            self.var_order.push((file, scope, key.1));
        }
        self.decl_types.insert(key, printed.clone());
        self.flow_types.insert(key, printed);
    }

    /// Narrow the flow type of `name` (visible from `scope`) to `inferred`
    /// when the declaration is absent or `*`; a declared annotation wins.
    /// An unknown (`None`) value resets narrowing back to the declaration.
    pub(crate) fn narrow_flow(
        &mut self,
        scope: ScopeId,
        name: ash_ids::Symbol,
        inferred: Option<ash_asc_parser::ast::TypeRef>,
    ) {
        let Some((bscope, _)) = self.binding_scope_of(scope, name.as_str()) else {
            return;
        };
        let key = (bscope, name);
        let declared = self
            .decl_types
            .get(&key)
            .cloned()
            .unwrap_or_else(|| ash_asc_parser::ast::TypeRef::any(Span::default()));
        if !declared.is_any() {
            self.flow_types.insert(key, declared);
            return;
        }
        self.flow_types.insert(
            key,
            inferred.unwrap_or_else(|| ash_asc_parser::ast::TypeRef::any(Span::default())),
        );
    }

    /// Innermost scope (from `scope` outward) binding `name`, with its kind.
    pub(crate) fn binding_scope_of(
        &self,
        mut scope: ScopeId,
        name: &str,
    ) -> Option<(ScopeId, BindingKind)> {
        loop {
            let s = &self.scopes[scope.0];
            if let Some(binding) = s.names.get(name) {
                return Some((scope, binding.kind.clone()));
            }
            scope = s.parent?;
        }
    }

    /// Catalog view for a type head: dotted heads resolve by their
    /// package hint; bare heads resolve lexically first — explicit
    /// import binding, then the scope package, then wildcard-import
    /// packages innermost-first (the `package_use_hit` order) —
    /// and only then the catalog's any-package fallback. A bare
    /// name must not land on an arbitrary same-short-name catalog
    /// class when a wildcard import names the intended package
    /// (`import flash.text.*` + `TextFormat` vs the playerglobal
    /// `com.adobe.tvsdk.mediacore:TextFormat` collision; ASC scopes
    /// carry wildcard packages in the lexical scope chain,
    /// `Context.java` scope chain `:827-845`).
    pub(crate) fn catalog_view(
        &self,
        head: &str,
        scope: ScopeId,
        classes: &dyn ClassCatalog,
    ) -> Option<ClassView> {
        let short = short_name(head).to_string();
        if let Some(i) = head.rfind(['.', ':']) {
            let hint = head[..i].trim_end_matches(['.', ':']);
            return classes.resolve_class(Some(hint), &short);
        }
        if let Some((_, BindingKind::Import { path, .. })) = self.binding_scope_of(scope, &short)
            && let Some(view) = classes.class_view(&path)
        {
            return Some(view);
        }
        let own = self.scopes[scope.0].package.clone().unwrap_or_default();
        if !own.is_empty()
            && let Some(view) = classes.class_view(&format!("{own}.{short}"))
        {
            return Some(view);
        }
        let mut current = Some(scope);
        while let Some(id) = current {
            for wildcard in &self.scopes[id.0].wildcards {
                if let Some(view) = classes.class_view(&format!("{}.{short}", wildcard.package)) {
                    return Some(view);
                }
            }
            current = self.scopes[id.0].parent;
        }
        classes.resolve_class(Some(&own), &short)
    }

    /// Call-slot resolution for `BareCall` (and `NewCall`): like
    /// [`Self::resolve_name`] but bindings from
    /// imports that resolve nowhere are ignored (a broken import contributes
    /// no call slot — mirroring `ConstantEvaluator`, where the slot lookup
    /// fails and `kError_Strict_PlainUndefinedMethod` fires). All other
    /// bindings (locals, members, builtins, resolving imports, external
    /// wildcards) count. `with` bodies still resolve everything. The
    /// shared `catalog` lets staged-sibling and SWC definitions count as
    /// resolving imports and wildcard hits.
    pub(crate) fn resolve_for_call(
        &self,
        mut scope: ScopeId,
        name: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        loop {
            let s = &self.scopes[scope.0];
            if s.kind == ScopeKind::With {
                return true;
            }
            if let Some(binding) = s.names.get(name) {
                match &binding.kind {
                    BindingKind::Import { path, .. } => {
                        if self.import_ok(ash_asc_parser::ast::ImportPath::parse(path), catalog) {
                            return true;
                        }
                        // Broken import: fall through to wildcards/parents.
                    }
                    _ => return true,
                }
            }
            for w in &s.wildcards {
                if w.external && !self.wildcard_strict {
                    return true;
                }
                if self
                    .packages
                    .get(&w.package)
                    .is_some_and(|p| package_has(p, name))
                {
                    return true;
                }
                if catalog.is_some_and(|c| c.has_definition(&format!("{}.{}", w.package, name))) {
                    return true;
                }
            }
            if let Some(parent) = s.parent {
                scope = parent;
            } else {
                return false;
            }
        }
    }

    /// Nearest enclosing class name for `scope`, or `None` outside classes
    /// (script-level code has no instance chain to walk).
    pub(crate) fn enclosing_class(&self, mut scope: ScopeId) -> Option<String> {
        loop {
            let current = &self.scopes[scope.0];
            if current.kind == ScopeKind::Class {
                return current.class_name.clone();
            }
            scope = current.parent?;
        }
    }

    /// Declared-or-narrowed static type of `name` visible from `scope`
    /// (`*` when absent/dynamic).
    pub(crate) fn static_type_of(
        &self,
        scope: ScopeId,
        name: ash_ids::Symbol,
    ) -> ash_asc_parser::ast::TypeRef {
        let Some((bscope, _)) = self.binding_scope_of(scope, name.as_str()) else {
            return ash_asc_parser::ast::TypeRef::any(Span::default());
        };
        let key = (bscope, name);
        self.flow_types
            .get(&key)
            .or_else(|| self.decl_types.get(&key))
            .cloned()
            .unwrap_or_else(|| ash_asc_parser::ast::TypeRef::any(Span::default()))
    }
}

impl Resolver {
    /// Record a [`UseKind::MemberAccess`] for an explicit-`this` member
    /// read/write (`this.x`): the reference strict-checks the member
    /// against the enclosing class (`Access of possibly undefined
    /// property …`). Nested closures resolve `this` through the scope
    /// set instead, so only direct-method depth (exactly one enclosing
    /// function scope) records a use. Call callees never reach here
    /// (`collect_call_callee` records `MethodCall`); assignment targets
    /// do, via `collect_assign_target`.
    pub(crate) fn note_this_member_access(
        &mut self,
        file: usize,
        scope: ScopeId,
        base: &Expr,
        selector: &Selector,
        kind: UseKind,
    ) {
        if matches!(base.kind, ExprKind::This)
            && let SelectorKind::Name(name) = &selector.kind
            && self.fn_depth(scope) == 1
            && let Some(receiver) = self.receiver_static(scope, base)
        {
            self.uses.push(Use {
                path: name.to_string(),
                span: after_dot(selector.span),
                scope,
                kind,
                receiver: Some(receiver),
                node: None,
                file,
            });
        }
    }

    /// Second strict check for compound `this.x op= …` targets: the
    /// reference evaluates the target as a load and a store, reporting
    /// unknown members twice. Plain `=` (store only) and `++`/`--`
    /// (single report) stay at one use, recorded by the `Member` arm.
    pub(crate) fn note_compound_this_member(
        &mut self,
        file: usize,
        scope: ScopeId,
        op: AssignOp,
        target: &Expr,
    ) {
        if op == AssignOp::Eq {
            return;
        }
        if let ExprKind::Member { base, selector } = &target.kind {
            self.note_this_member_access(file, scope, base, selector, UseKind::MemberAccess);
        }
    }

    /// Number of enclosing function scopes of `scope` (1 = directly in a
    /// method body, 2+ = inside a nested closure, 0 = script level).
    /// Blocks and `with`/filter scopes introduce no function scope.
    pub(crate) fn fn_depth(&self, mut scope: ScopeId) -> usize {
        let mut depth = 0;
        loop {
            let current = &self.scopes[scope.0];
            if current.kind == ScopeKind::Function {
                depth += 1;
            }
            match current.parent {
                Some(parent) => scope = parent,
                None => return depth,
            }
        }
    }

    /// `true` when a scope binding (any enclosing scope, no wildcard or
    /// `with` open-world rule) names `name`.
    pub(crate) fn binds_name(&self, mut scope: ScopeId, name: &str) -> bool {
        loop {
            let s = &self.scopes[scope.0];
            if s.names.contains_key(name) {
                return true;
            }
            match s.parent {
                Some(parent) => scope = parent,
                None => return false,
            }
        }
    }

    /// Mark a bare identifier used as the base of a member expression (the
    /// head of a dotted reference such as `helpers.Util.run()`). Java folds
    /// that head into a qualified identifier (`NodeFactory.java:1328-1387`),
    /// so it is never evaluated as a standalone value.
    /// Report a bare known-package name used as a value (not a dotted
    /// qualifier head). Java sets `selector.is_package` for a bare identifier
    /// in `compound_names` (`NodeFactory.java:1398-1406`), then
    /// `ConstantEvaluator.java:1329-1331` reports
    /// `kError_IllegalPackageReference` (1182, "Package cannot be used as a
    /// value: %s." — `ErrorConstants.java:169,374`) when it has no slot. The
    /// `unresolved` call supplies the preceding undefined-property error,
    /// mirroring `ConstantEvaluator.java:1318-1324`.
    pub(crate) fn package_value_is_error(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if use_.kind != UseKind::Load
            || self.is_member_base(use_.file, use_.node)
            || !(self.packages.contains_key(&use_.path)
                || catalog.is_some_and(|c| c.has_package(&use_.path)))
        {
            return false;
        }
        self.unresolved(use_, &use_.path);
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!("Package cannot be used as a value: {}.", use_.path),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::Uncoded,
        });
        true
    }
}
