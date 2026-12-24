//! Semantics: static-call receiver resolution (`Helper` in
//! `Helper.run()`), split from `deps.rs` for the line cap.

use super::core::{Resolver, is_external};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{BindingKind, ScopeId, ScopeKind};

impl Resolver {
    /// Resolve a static-call receiver to its class QName, or `None`
    /// for locals/params and unverified names. Verification mirrors
    /// the load arm ([`Resolver::resolve_bare`]): explicit imports
    /// edge when the candidate is known *and* is external or
    /// catalog-verified (a staged sibling's definition), wildcard
    /// imports edge through candidates verified against the local
    /// package tables or the catalog, and a same-package sibling
    /// edges through the catalog — Java evaluates every imported
    /// program into the import frame (`FlowAnalyzer.processImports`,
    /// `FlowAnalyzer.java:2547-2582`), so an imported class resolves
    /// as a static-call receiver exactly like a load, and runtime
    /// unresolved names transfer to `unit.expressions`
    /// (`As3Compiler.java:606-609`), which the linker folds into
    /// link deps. An unverified guess would mint junk deps, so
    /// catalog-less harvests keep the external-prefix-only rule
    /// for the explicit-import arm.
    pub(crate) fn resolve_call_base(
        &self,
        name: &str,
        scope: ScopeId,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Option<String> {
        let mut wildcards: Vec<String> = Vec::new();
        let mut current = scope;
        loop {
            let scoped = &self.scopes[current.0];
            if scoped.kind == ScopeKind::With {
                return None;
            }
            if let Some(binding) = scoped.lookup_any(name) {
                return match &binding.kind {
                    BindingKind::Import { path, .. } => {
                        let candidate = normalize_qname(path);
                        // Mirror the load arm's import resolution
                        // (`resolve_bare`): a catalog-verified staged
                        // sibling (`import helpers.Util; Util.make(…)`)
                        // edges exactly like `new Util()` / `Util.KIND`
                        // do — without the edge the linker drops the
                        // sibling unit and the receiver load fails at
                        // runtime (`ReferenceError #1065`). Catalog-less
                        // harvests keep the external-prefix rule.
                        (self.candidate_known(&candidate, catalog)
                            && (is_external(&candidate)
                                || catalog.is_some_and(|c| c.has_definition(&candidate))))
                        .then_some(candidate)
                    }
                    _ => None,
                };
            }
            for wildcard in &scoped.wildcards {
                if !wildcards.contains(&wildcard.package) {
                    wildcards.push(wildcard.package.clone());
                }
            }
            match scoped.parent {
                Some(parent) => current = parent,
                None => break,
            }
        }
        // No binding in any scope: verified wildcard candidates only
        // (package tables or catalog, like `resolve_bare`'s wildcard
        // pass — a wildcard-imported staged sibling edges too).
        for pkg in &wildcards {
            let candidate = format!("{pkg}.{name}");
            if self.qualified_definition(&candidate, catalog) {
                return Some(candidate);
            }
        }
        // Same-package sibling in another file (`Utils.check(…)`):
        // mirror `resolve_bare`'s package step through the catalog
        // (the empty package resolves the bare name itself; file
        // scope's missing package is the empty package).
        let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        let candidate = if pkg.is_empty() {
            name.to_string()
        } else {
            format!("{pkg}.{name}")
        };
        if catalog.is_some_and(|c| c.has_definition(&candidate)) {
            return Some(candidate);
        }
        None
    }

    /// First wildcard candidate the catalog-less external-prefix
    /// fallback accepts (`resolve_bare` step 2 fallback): the
    /// unverified guess catalog-less harvests record as before.
    pub(crate) fn unverified_wildcard_guess(
        &self,
        wildcards: &[String],
        name: &str,
    ) -> Option<String> {
        wildcards.iter().find_map(|pkg| {
            let candidate = format!("{pkg}.{name}");
            self.candidate_known(&candidate, None).then_some(candidate)
        })
    }
}
