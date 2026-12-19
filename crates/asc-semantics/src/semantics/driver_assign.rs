//! Semantics: strict bare-assignment target checks at finish
//! (`ConstantEvaluator.java:1307-1316`): targets re-resolve against
//! hoisted declarations, package siblings, the catalog, and
//! inherited members; the sloppy implicit file binding never
//! counts, and compound targets report twice.

use super::core::{Resolver, Use, UseKind};
use super::deps::DefinitionCatalog;
use super::symbols::{ScopeId, ScopeKind};
use super::util::package_has;
use crate::typed::ClassCatalog;
use asc_parser::diag::AscCode;

impl Resolver {
    /// Strict bare-assignment targets (`ConstantEvaluator.java:
    /// 1307-1316`): unresolved at collection, re-resolved at finish
    /// against hoisted declarations, package siblings, the catalog,
    /// and inherited class members. The implicit file-scope global
    /// the collector binds for sloppy mode never counts as a
    /// resolution here. Compound targets report twice (load + set).
    pub(crate) fn check_assign_target_use(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
        classes: Option<&dyn ClassCatalog>,
    ) {
        // Class-member function targets resolve by name yet still
        // take the trait check below (a getter binding is not a
        // writable slot); every other resolved target is done.
        if self.resolve_name_real(use_.scope, &use_.path)
            && !self.is_class_member_fn(use_.scope, &use_.path)
        {
            return;
        }
        if let Some(class) = self.enclosing_class(use_.scope) {
            // Bare store to a getter-only member of the enclosing
            // class: the reference reports the inaccessible
            // instance-scope access first
            // (`ConstantEvaluator.java:1286-1292`), then the
            // set-expression read-only error (`:973-1004`) — once
            // each, compound stores included (reference-probed).
            if let Some(defining) = self.bare_assign_getter_only(use_, &class, classes) {
                self.push_inaccessible(use_, &defining);
                self.push_read_only(use_);
                return;
            }
            // Bare store to a method of the enclosing class: the
            // same inaccessible instance-scope prefix
            // (`ConstantEvaluator.java:1286-1292`), then the
            // defined-function error (`:947-967,980-998`) —
            // reference-probed pair, compound included.
            if let Some(display) = self.bare_assign_function(use_, &class, classes) {
                self.push_inaccessible(use_, &display);
                self.push_function_assign(use_);
                return;
            }
            // Inherited defined const (`FF = …` over a
            // null-initialized base `Function` const): the
            // defined-function/class error alone (`:935-967`).
            if let Some(kind) = self.bare_assign_defined_const(use_, &class, classes) {
                self.push_defined_const(use_, kind);
                return;
            }
            // Inherited const member (`K = …` in a subclass): no
            // binding names it at collection (the defining class
            // binds its own consts, diagnosed there), so the
            // inherited slot check happens here
            // (`ConstantEvaluator.java:969-971`).
            if self.bare_assign_const(use_, &class, classes) {
                self.push_const_assign(use_);
                return;
            }
            if self.bare_member_found(use_, &class, classes) {
                return;
            }
        }
        if self.resolve_in_package(use_.scope, &use_.path, catalog)
            || self.resolve_for_call_real(use_.scope, &use_.path, catalog)
        {
            return;
        }
        if !self.strict {
            return;
        }
        let count = usize::from(use_.kind == UseKind::AssignTargetCompound) + 1;
        for _ in 0..count {
            self.diagnostics.push(super::symbols::Diagnostic {
                path: self.files[use_.file].clone(),
                message: format!(
                    "Access of undefined property {}.{}",
                    use_.path,
                    super::util::position_trailer(&use_.span)
                ),
                span: use_.span,
                severity: super::symbols::Severity::Error,
                code: AscCode::UnfoundProperty,
            });
        }
    }

    /// Like [`Self::resolve_name`] but an implicit-globals file
    /// binding never counts as a resolution (the sloppy-mode store
    /// the collector created for this very target).
    pub(crate) fn resolve_name_real(&self, mut scope: ScopeId, name: &str) -> bool {
        loop {
            let s = &self.scopes[scope.0];
            if s.kind == ScopeKind::With {
                return true;
            }
            if s.names.contains_key(name)
                && !self
                    .implicit_globals
                    .contains(&(scope, flex_ids::Symbol::intern(name)))
            {
                return true;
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
            }
            if let Some(parent) = s.parent {
                scope = parent;
            } else {
                return false;
            }
        }
    }

    /// `resolve_for_call` with implicit file bindings treated as
    /// broken imports (fall through): the sloppy store created for
    /// this very target must not resolve it.
    pub(crate) fn resolve_for_call_real(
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
                let implicit = self
                    .implicit_globals
                    .contains(&(scope, flex_ids::Symbol::intern(name)));
                match &binding.kind {
                    super::symbols::BindingKind::Import { path, .. } if !implicit => {
                        if self.import_ok(path, path.ends_with(".*"), catalog) {
                            return true;
                        }
                    }
                    _ if !implicit => return true,
                    _ => {}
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
}
