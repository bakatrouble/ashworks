//! Semantics: driver resolve helpers (split out of `driver.rs`
//! for the layout cap; behavior unchanged): `use namespace`
//! directives, dotted paths, and scope/package resolution.

use super::core::{Resolver, Use, is_external, split_dotted};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{ScopeId, ScopeKind};
use super::util::package_has;

impl Resolver {
    /// `use namespace N`: scope bindings (definitions and imports) win;
    /// otherwise the namespace tables, external prefixes, and the driver
    /// catalog decide.
    pub(crate) fn check_use_directive(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
    ) {
        if self.resolve_name(use_.scope, &use_.path) {
            return;
        }
        let known = self
            .packages
            .values()
            .any(|symbols| symbols.namespaces.contains_key(&use_.path));
        if known
            || is_external(&use_.path)
            || catalog.is_some_and(|c| c.has_definition(&normalize_qname(&use_.path)))
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// One dotted path (`flash.utils.Foo`, `helpers.Util.run`): package
    /// tables first, then the scope head, then the same-package rule and
    /// the driver catalog (staged siblings, SWC seeds).
    pub(crate) fn check_dotted_use(&mut self, use_: &Use, catalog: Option<&dyn DefinitionCatalog>) {
        if let Some((pkg, item)) = split_dotted(&use_.path) {
            if self.packages.get(pkg).is_some_and(|p| package_has(p, item)) {
                return;
            }
            if is_external(&use_.path) {
                return;
            }
            // Fall back to the first segment as a plain name.
            let first = use_.path.split('.').next().unwrap_or(&use_.path);
            if self.resolve_name(use_.scope, first) {
                return;
            }
            // Same-package rule on the full path's package.
            if self.resolve_in_package(use_.scope, &use_.path, catalog) {
                return;
            }
            // Staged siblings and SWC seeds (the driver catalog):
            // `helpers.Util` resolves when another unit defines it.
            if self.candidate_known(&normalize_qname(&use_.path), catalog) {
                return;
            }
            self.unresolved(use_, &use_.path);
        }
    }

    /// Scope chain + wildcard imports + `with` short-circuit.
    pub(crate) fn resolve_name(&self, mut scope: ScopeId, name: &str) -> bool {
        loop {
            let s = &self.scopes[scope.0];
            if s.kind == ScopeKind::With {
                return true;
            }
            if s.names.contains_key(name) {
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

    /// Same-package names may live in another source file — or in the
    /// shared cross-unit tables (staged siblings, SWC seeds) the driver
    /// passes to [`Resolver::finish_with_catalog`].
    pub(crate) fn resolve_in_package(
        &self,
        scope: ScopeId,
        name: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        // File scope carries no package: definitions outside every
        // `package` block are file-internal (`Context.java:196-203`
        // names their namespace from the file), and their bare
        // references resolve in the empty (default) package like
        // packaged top-level definitions do.
        let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        if let Some(symbols) = self.packages.get(&pkg)
            && package_has(symbols, name)
        {
            return true;
        }
        if pkg.is_empty() {
            // Top-level siblings (`P.as` next to the target) register
            // their bare name as a unit definition; the catalog sees
            // them once `resolveInheritance` runs (staged-sibling and
            // SWC-seed lookups share this path).
            if catalog.is_some_and(|c| c.has_definition(name)) {
                return true;
            }
        } else {
            let qname = format!("{pkg}.{name}");
            if catalog.is_some_and(|c| c.has_definition(&qname)) {
                return true;
            }
        }
        false
    }
}
