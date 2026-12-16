//! Trait-chain lookup for assignment checks: applicable member
//! details for a name over a receiver type's chain (same-file
//! definitions first, then the shared catalog), with strict
//! completeness for base links — a setter or const slot may live
//! in an unseen ancestor (split accessors), so an unresolved
//! base keeps callers silent. Used by the read-only check
//! (`assign_readonly.rs`) and the const check
//! (`assign_const.rs`).

use super::core::{Resolver, type_head};
use super::symbols::ScopeId;
use crate::type_lattice::short_name;
use crate::typed::{ClassCatalog, MemberDetail, NsKind};
use std::collections::HashSet;

/// Trait evidence for one member name over a class chain.
pub(crate) struct TraitLookup {
    /// Applicable details (matching staticness and namespace),
    /// most-derived class first.
    pub(crate) details: Vec<MemberDetail>,
    /// Short name of the first class contributing a getter-only
    /// detail (the inaccessible-property message's static type).
    pub(crate) defining: Option<String>,
    /// Every base-class link resolved. Interfaces are best-effort:
    /// a class must implement them itself, so a missing interface
    /// view cannot hide a setter slot the base chain lacks.
    pub(crate) complete: bool,
}

/// One class-chain link's traits and parents.
struct TraitLink {
    pub(crate) details: Vec<MemberDetail>,
    base: Option<String>,
    interfaces: Vec<String>,
    is_dynamic: bool,
    short: String,
}

/// A detail that reads but never writes: a getter with no setter,
/// method, or data slot (`MemberDetail` shape of an ABC Getter
/// trait, `abc_sig.rs` in flex-compiler-core).
pub(crate) fn getter_only_shape(detail: &MemberDetail) -> bool {
    detail.has_get && !detail.has_set && !detail.has_method && !detail.is_data
}

impl Resolver {
    /// Applicable trait details for `name` on `ty`'s chain.
    /// The walk mirrors `chain_has_or_unknown` (same-file links
    /// first, then the shared tables), but completeness is strict
    /// for base links: a setter may live in an unseen ancestor
    /// (split accessors), so an unresolved base keeps the caller
    /// silent instead of diagnosing read-only.
    pub(crate) fn lookup_traits(
        &self,
        ty: &str,
        name: &str,
        is_static: bool,
        scope: ScopeId,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
    ) -> TraitLookup {
        let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        let mut lookup = TraitLookup {
            details: Vec::new(),
            defining: None,
            complete: true,
        };
        let Some(first) = self.trait_link(ty, scope, file, classes) else {
            lookup.complete = false;
            return lookup;
        };
        if first.is_dynamic {
            lookup.complete = false;
            return lookup;
        }
        let mut stack: Vec<(TraitLink, bool)> = vec![(first, true)];
        let mut seen: HashSet<String> = HashSet::from([type_head(ty).to_string()]);
        let mut steps = 0;
        while let Some((link, required)) = stack.pop() {
            steps += 1;
            if steps > 256 {
                lookup.complete = false;
                break;
            }
            for detail in &link.details {
                if detail.name == name
                    && detail.is_static == is_static
                    && trait_ns_applicable(detail, &pkg)
                {
                    if lookup.defining.is_none() && getter_only_shape(detail) {
                        lookup.defining = Some(link.short.clone());
                    }
                    lookup.details.push(detail.clone());
                }
            }
            let mut parents: Vec<(String, bool)> = link
                .interfaces
                .iter()
                .map(|iface| (iface.clone(), false))
                .collect();
            if let Some(base) = &link.base {
                parents.push((base.clone(), required));
            }
            for (parent, parent_required) in parents {
                let head = type_head(&parent).to_string();
                if !seen.insert(head.clone()) {
                    continue;
                }
                match self.trait_link(&head, scope, file, classes) {
                    Some(next) => stack.push((next, parent_required)),
                    None => {
                        if parent_required {
                            lookup.complete = false;
                        }
                    }
                }
            }
        }
        lookup
    }

    /// One chain link by type head: same-file definition first
    /// (file-trusted, like `local_link`), then the shared tables.
    fn trait_link(
        &self,
        head: &str,
        scope: ScopeId,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<TraitLink> {
        let short = short_name(head).to_string();
        if let Some(info) = self.find_class_in_file(&short, scope, file) {
            let mut interfaces = info.interfaces.clone();
            interfaces.extend(info.bases.iter().cloned());
            return Some(TraitLink {
                details: info.member_details.clone(),
                base: info.base.clone(),
                interfaces,
                is_dynamic: info.is_dynamic,
                short,
            });
        }
        let classes = classes?;
        let (hint, simple) = match head.rfind(['.', ':']) {
            Some(i) => (
                Some(head[..i].trim_end_matches(['.', ':']).to_string()),
                short.clone(),
            ),
            None => (self.scopes[scope.0].package.clone(), short.clone()),
        };
        let view = classes.resolve_class(hint.as_deref(), &simple)?;
        Some(TraitLink {
            details: view.member_details,
            base: view.base,
            interfaces: view.interfaces,
            is_dynamic: false,
            short,
        })
    }
}

/// Namespace applicability for an unqualified assignment: public
/// traits always apply, internal traits apply inside their own
/// package, and detail rows without recorded namespaces (hermetic
/// fixtures) stay applicable. Private/protected/custom traits are
/// not reachable through a plain-name store from here.
fn trait_ns_applicable(detail: &MemberDetail, pkg: &str) -> bool {
    detail.namespaces.is_empty()
        || detail.namespaces.iter().any(|ns| {
            ns.kind == NsKind::Public
                || ns.uri.is_empty()
                || (ns.kind == NsKind::Internal && ns.uri == pkg)
        })
}
