//! Semantics: driver resolve helpers (split out of `driver.rs`
//! for the layout cap; behavior unchanged): `use namespace`
//! directives, dotted paths, and scope/package resolution.

use super::core::{Resolver, Use, is_external};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{BindingKind, ScopeId, ScopeKind};
use super::util::package_has;
use ash_ids::QName;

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
        // A namespace definition lives in its declaring package
        // (`package mx.core { namespace mx_internal; }` is
        // `mx.core.mx_internal`): the bare use name also tries
        // the scope-package qualification, mirroring the
        // reference's `findDefinition` pull by qualified name.
        let qualified = {
            let pkg = self.scopes[use_.scope.0]
                .package
                .clone()
                .unwrap_or_default();
            if pkg.is_empty() {
                None
            } else {
                Some(super::util::qualify(Some(&pkg), &use_.path))
            }
        };
        if known
            || is_external(&use_.path)
            || catalog.is_some_and(|c| {
                c.has_definition(&normalize_qname(&use_.path))
                    || qualified
                        .as_deref()
                        .is_some_and(|q| c.has_definition(&normalize_qname(q)))
            })
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// One dotted path (`flash.utils.Foo`, `helpers.Util.run`): the
    /// chain resolves only when its definition is in scope in this
    /// file ([`Self::dotted_definition_qname`]); catalog/SWC knowledge
    /// alone never puts a package in scope.
    pub(crate) fn check_dotted_use(&mut self, use_: &Use, catalog: Option<&dyn DefinitionCatalog>) {
        if self
            .dotted_definition_qname(use_.scope, &use_.path, catalog)
            .is_some()
        {
            return;
        }
        // Base positions resolve the qualified name directly
        // against the definition catalog: driver inheritance
        // resolution (`findDefinition` pull, `CompilerAPI.java:
        // 3903-3914`) registers the sourcepath unit before analyze,
        // so a catalog-known qualified base is in scope regardless
        // of import coverage — a same-named local declaration does
        // not shadow it (`class MenuButton extends obj.MenuButton`
        // compiles in the reference). Type/value positions keep the
        // strict in-scope rule above.
        if use_.kind == super::core::UseKind::Base
            && catalog.is_some_and(|c| {
                let segments: Vec<&str> = use_.path.split('.').collect();
                (2..=segments.len())
                    .rev()
                    .any(|end| c.has_definition(&normalize_qname(&segments[..end].join("."))))
            })
        {
            return;
        }
        // Fall back to the first segment as a plain name (scope
        // chain, then package tables incl. the default-package
        // fallback in `resolve_in_package`).
        let first = use_.path.split('.').next().unwrap_or(&use_.path);
        if self.resolve_name(use_.scope, first)
            || self.resolve_in_package(use_.scope, first, catalog)
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// Definition QName a dotted chain (`a.b.C.m`) resolves to when the
    /// definition is *in scope in this file*: ASC folds the chain to a
    /// qualified identifier (`NodeFactory.java:1328-1384`) and resolves
    /// it through the scope chain — same-program definitions, exact
    /// imports of the definition, wildcard imports of its package, or
    /// the same-package rule. A definition the catalog merely knows
    /// (source-path sibling, SWC seed, another unit's import) is NOT
    /// in scope: `helpers.Util.run()` with no import errors
    /// `Access of undefined property helpers` even when
    /// `helpers/Util.as` sits on the source path, and likewise for
    /// framework packages (`mx.utils.StringUtil.trim()`).
    /// Longest known prefix wins; with no catalog (hermetic/open
    /// world) external prefixes count as known and in scope.
    pub(crate) fn dotted_definition_qname(
        &self,
        scope: ScopeId,
        path: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Option<String> {
        let segments: Vec<&str> = path.split('.').collect();
        if segments.len() < 2 {
            return None;
        }
        let current_pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        for end in (2..=segments.len()).rev() {
            let prefix = segments[..end].join(".");
            let qname = QName::try_parse_dotted(&prefix)?;
            let in_program = self
                .packages
                .get(qname.package().as_str())
                .is_some_and(|p| package_has(p, qname.local().as_str()));
            let catalog_known =
                catalog.is_some_and(|c| c.has_definition(&normalize_qname(&prefix)));
            let known = in_program
                || catalog_known
                || (catalog.is_none() && is_external(&prefix))
                || (self.generated && is_external(&prefix));
            if !known {
                continue;
            }
            if in_program
                || self.import_covers_dotted(scope, &prefix)
                || qname.package().as_str() == current_pkg.as_str()
                || (catalog.is_none() && is_external(&prefix))
                || (self.generated && is_external(&prefix))
                // Generated-source units only: dotted names the
                // generator emitted were resolved by the builder
                // through the type table (`CompilerAPI.findDefinition`
                // staging), so catalog knowledge puts them in scope —
                // hand-written and script-body dotted chains keep the
                // strict per-file import rule above.
                || (self.dotted_catalog && catalog_known)
            {
                return Some(prefix);
            }
        }
        None
    }

    /// Whether an exact import of `prefix` or a wildcard import of its
    /// package is declared in scope (walking the scope chain).
    fn import_covers_dotted(&self, mut scope: ScopeId, prefix: &str) -> bool {
        let Some(qname) = QName::try_parse_dotted(prefix) else {
            return false;
        };
        loop {
            let s = &self.scopes[scope.0];
            if let Some(binding) = s.lookup_any(qname.local().as_str())
                && matches!(&binding.kind, BindingKind::Import { path, .. } if normalize_qname(path) == prefix)
            {
                return true;
            }
            if s.wildcards
                .iter()
                .any(|w| w.package == qname.package().as_str())
            {
                return true;
            }
            if let Some(parent) = s.parent {
                scope = parent;
            } else {
                return false;
            }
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
            // Default-package fallback: definitions in the empty
            // package are visible from named packages without an
            // import (packaged files use a default-package class
            // such as `g` unqualified; the reference compiles).
            if self
                .packages
                .get("")
                .is_some_and(|symbols| package_has(symbols, name))
            {
                return true;
            }
            if catalog.is_some_and(|c| c.has_definition(name)) {
                return true;
            }
        }
        false
    }
}
