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
#[allow(
    clippy::struct_excessive_bools,
    reason = "seen flags are independent slot-null witnesses (hasNameUnqualified family), not a state machine"
)]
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
    /// Any trait with this name at the requested staticness, on
    /// any namespace (the Java `hasNameUnqualified` witness for
    /// the slot-null branch, `ConstantEvaluator.java:1013-1015`).
    pub(crate) seen_matching: bool,
    /// Any trait with this name at any staticness: distinguishes
    /// absent names (the `this.` load check owns those) from
    /// static/instance mismatches.
    pub(crate) seen_any: bool,
    /// A matching-staticness trait under a `private` namespace
    /// (inaccessible-property witness, ibid.).
    pub(crate) seen_private_matching: bool,
    /// A matching-staticness trait under an `internal` namespace
    /// of another package (inapplicable here, ibid.).
    pub(crate) seen_internal_matching: bool,
    /// A matching-staticness trait under a `protected`
    /// namespace (inapplicable here unless the enclosing class
    /// is the defining class or a subclass of it).
    pub(crate) seen_protected_matching: bool,
    /// Qualified name of the class whose link contributed the
    /// first protected matching trait (the subclass gate).
    pub(crate) protected_defining_qname: Option<String>,
    /// Qualified name of the receiver's own class (first link),
    /// for the possibly-undefined message's static type.
    pub(crate) receiver_qname: Option<String>,
    /// The receiver class's trait list is partial (synthesized
    /// `.mxml` document class): absence diagnoses stay silent.
    pub(crate) first_partial: bool,
}

/// One class-chain link's traits and parents.
pub(crate) struct TraitLink {
    pub(crate) details: Vec<MemberDetail>,
    pub(crate) base: Option<String>,
    interfaces: Vec<String>,
    is_dynamic: bool,
    short: String,
    pub(crate) qname: String,
    partial: bool,
}

/// A detail that reads but never writes: a getter with no setter,
/// method, or data slot (`MemberDetail` shape of an ABC Getter
/// trait, `abc_sig.rs` in flex-compiler-core).
pub(crate) fn getter_only_shape(detail: &MemberDetail) -> bool {
    detail.has_get && !detail.has_set && !detail.has_method && !detail.is_data
}

/// Record one trait detail into the lookup: seen-witness flags
/// for every name match, applicable details for the checks.
fn record_detail(
    lookup: &mut TraitLookup,
    link: &TraitLink,
    detail: &MemberDetail,
    name: &str,
    is_static: bool,
    pkg: &str,
) {
    if detail.name != name {
        return;
    }
    lookup.seen_any = true;
    if detail.is_static != is_static {
        return;
    }
    lookup.seen_matching = true;
    if trait_ns_applicable(detail, pkg) {
        if lookup.defining.is_none() && getter_only_shape(detail) {
            lookup.defining = Some(link.short.clone());
        }
        lookup.details.push(detail.clone());
        return;
    }
    if detail
        .namespaces
        .iter()
        .any(|ns| ns.kind == NsKind::Private)
    {
        lookup.seen_private_matching = true;
    }
    if detail
        .namespaces
        .iter()
        .any(|ns| ns.kind == NsKind::Internal)
    {
        lookup.seen_internal_matching = true;
    }
    if detail
        .namespaces
        .iter()
        .any(|ns| ns.kind == NsKind::Protected)
    {
        lookup.seen_protected_matching = true;
        if lookup.protected_defining_qname.is_none() {
            lookup.protected_defining_qname = Some(link.qname.clone());
        }
    }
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
            seen_matching: false,
            seen_any: false,
            seen_private_matching: false,
            seen_internal_matching: false,
            seen_protected_matching: false,
            protected_defining_qname: None,
            receiver_qname: None,
            first_partial: false,
        };
        let Some(first) = self.trait_link(ty, scope, file, classes) else {
            lookup.complete = false;
            return lookup;
        };
        lookup.receiver_qname = Some(first.qname.clone());
        lookup.first_partial = first.partial;
        // A dynamic receiver class resolves slots dynamically
        // (`ObjectValue.isDynamic`): its own traits still type
        // intermediate chain segments, but completeness stays
        // false so final-segment diagnoses stay silent.
        let first_required = !first.is_dynamic;
        if first.is_dynamic {
            lookup.complete = false;
        }
        let mut stack: Vec<(TraitLink, bool)> = vec![(first, first_required)];
        let mut seen: HashSet<String> = HashSet::from([type_head(ty).to_string()]);
        let mut steps = 0;
        while let Some((link, required)) = stack.pop() {
            steps += 1;
            if steps > 256 {
                lookup.complete = false;
                break;
            }
            for detail in &link.details {
                record_detail(&mut lookup, &link, detail, name, is_static, &pkg);
            }
            let mut parents: Vec<(String, bool)> = link
                .interfaces
                .iter()
                .map(|iface| (iface.clone(), false))
                .collect();
            // Class-form slot lookup sees only the named class's
            // own statics (a superclass's statics are possibly-
            // undefined through the subclass class object,
            // reference-probed); instance lookup walks bases.
            if !is_static && let Some(base) = &link.base {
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
    pub(crate) fn trait_link(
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
                qname: info.fqname.clone(),
                partial: false,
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
            is_dynamic: view.is_dynamic,
            short,
            qname: view.qname.clone(),
            partial: view.partial_traits,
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
