//! Semantics: static-call receiver resolution (`Helper` in
//! `Helper.run()`), split from `deps.rs` for the line cap.

use super::core::{Resolver, is_external};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{BindingKind, ScopeId, ScopeKind};

impl Resolver {
    /// Resolve a static-call receiver to its imported class QName,
    /// or `None` for locals/params, source siblings (compiled units
    /// in their own right — the reference records no edge for
    /// them), and unbound names. Wildcard imports fall back
    /// innermost-first when no scope binds the name, but only
    /// through candidates verified against the local package
    /// tables or the catalog (and only for external packages, like
    /// the explicit-import arm) — an unverified guess here would
    /// mint junk deps. Java evaluates every imported program into
    /// the import frame (`FlowAnalyzer.processImports`,
    /// `FlowAnalyzer.java:2547-2582`), so a wildcard-imported class
    /// resolves as a static-call receiver exactly like an explicitly
    /// imported one (`Alert.show(…)` under `import mx.controls.*;`).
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
            if let Some(binding) = scoped.names.get(name) {
                return match &binding.kind {
                    BindingKind::Import { path, .. } => {
                        let candidate = normalize_qname(path);
                        (is_external(&candidate) && self.candidate_known(&candidate, catalog))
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
        // (external packages, like the explicit-import arm above).
        for pkg in &wildcards {
            let candidate = format!("{pkg}.{name}");
            if is_external(&candidate) && self.qualified_definition(&candidate, catalog) {
                return Some(candidate);
            }
        }
        None
    }
}
