//! Semantics: dependency harvest entry (`referenced_definitions`)
//! plus the package-only resolution guard, split from `deps.rs`
//! for the line cap.

use std::collections::HashSet;

use super::core::Resolver;
use super::deps::{DefinitionCatalog, DepKind, Dependency};

impl Resolver {
    #[must_use]
    pub fn referenced_definitions(
        &self,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Vec<Dependency> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for use_ in &self.uses {
            let Some((qname, kind)) = self.resolve_use_qname(use_, catalog) else {
                continue;
            };
            // Per-category membership (Java's `expressions`/`types`/…
            // sets are independent): dedup by `(qname, kind)` so a name
            // used as both type and value yields both entries.
            if seen.insert((qname.clone(), kind)) {
                out.push(Dependency { qname, kind });
            }
        }
        out
    }

    /// `true` when `qname` resolved only to its package head: a
    /// dotted chain recorded up to the package (the receiver of a
    /// qualified call, `mx.states` in `mx.states.SetProperty(x)`)
    /// resolves through the external-prefix leniency to the package
    /// itself, which is not a definition — minting an edge to the
    /// bare package makes the linker expand it to every definition
    /// in the package. Requires positive package knowledge (catalog
    /// or local package tables) with no matching definition;
    /// merely-unknown names stay, so catalog-less harvests keep
    /// their import edges. Namespace-kind deps are exempt.
    pub(crate) fn is_package_only_resolution(
        &self,
        qname: &str,
        kind: DepKind,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        kind != DepKind::Namespace
            && (qname.contains('.') || qname.contains(':'))
            && !self.qualified_definition(qname, catalog)
            && (catalog.is_some_and(|known| known.has_package(qname))
                || self.packages.contains_key(qname))
    }
}
