//! Trait-chain lookup for assignment checks: applicable member
//! details for a name over a receiver type's chain (same-file
//! definitions first, then the shared catalog), with strict
//! completeness for base links — a setter or const slot may live
//! in an unseen ancestor (split accessors), so an unresolved
//! base keeps callers silent. Used by the read-only check
//! (`assign_readonly.rs`) and the const check
//! (`assign_const.rs`).

use super::core::Resolver;
use super::symbols::ScopeId;
use crate::type_lattice::short_name;
use crate::typed::{ClassCatalog, MemberDetail, NamespaceView, NsKind};
use std::collections::HashSet;

/// Enclosing-class context for namespace accessibility of a trait
/// (`hasNameUnqualified` / `getSlot` take token and namespace).
struct AccessCtx {
    pkg: String,
    /// Normalized QName of the innermost enclosing class, if any.
    enclosing: Option<String>,
    /// Normalized QNames of the enclosing class and its ancestors.
    chain: HashSet<String>,
    /// Protected traits apply only through enclosing-class-typed
    /// (or `super`/`this`) receivers (`FlowAnalyzer.java:4680-4692,
    /// 6451-6468`; `ObjectValue.java:338-339,438-444`).
    protected_receiver_ok: bool,
}

/// Trait evidence for one member name over a class chain.
#[expect(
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
    /// GET-capable trait at matching staticness (load/call
    /// `hasNameUnqualified` witness, `:800-820`).
    pub(crate) seen_get_matching: bool,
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
    /// A protected trait at this staticness was skipped solely
    /// because the receiver is typed as a supertype of the
    /// enclosing class (the slot-null branch must report
    /// inaccessible, not possibly-undefined).
    pub(crate) protected_receiver_mismatch: bool,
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
    pub(crate) base: Option<asc_parser::ast::TypeRef>,
    interfaces: Vec<asc_parser::ast::TypeRef>,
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
    access: &AccessCtx,
) {
    if detail.name != name {
        return;
    }
    lookup.seen_any = true;
    if detail.is_static != is_static {
        return;
    }
    lookup.seen_matching = true;
    if detail.has_get || detail.has_method || detail.is_data {
        lookup.seen_get_matching = true;
    }
    if trait_accessible(detail, &link.qname, access) {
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
    if !access.protected_receiver_ok
        && detail
            .namespaces
            .iter()
            .any(|ns| matches!(ns.kind, NsKind::Protected | NsKind::StaticProtected))
    {
        lookup.protected_receiver_mismatch = true;
    }
}

/// Normalized QName comparison (`helpers:Holder` ≡ `helpers.Holder`).
fn norm_qname(q: &str) -> String {
    q.trim_start_matches(':').replace(':', ".")
}

impl Resolver {
    /// Enclosing-class chain for accessibility: innermost class QName
    /// plus every ancestor reachable through `trait_link`.
    fn access_context(
        &self,
        scope: ScopeId,
        pkg: &str,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
    ) -> AccessCtx {
        let mut ctx = AccessCtx {
            pkg: pkg.to_string(),
            enclosing: None,
            chain: HashSet::new(),
            // Filled by `lookup_traits` once the receiver's own
            // class link is known (class-form receivers are always
            // allowed — static protected members are visible through
            // the defining class object, reference-probed).
            protected_receiver_ok: true,
        };
        let mut current = self.enclosing_class(scope);
        let mut link = current
            .take()
            .and_then(|name| self.trait_link(&name, scope, file, classes));
        for _ in 0..64 {
            let Some(found) = link else {
                break;
            };
            let qname = norm_qname(&found.qname);
            if ctx.enclosing.is_none() {
                ctx.enclosing = Some(qname.clone());
            }
            if !ctx.chain.insert(qname) {
                break;
            }
            let Some(base) = found.base else {
                break;
            };
            link = self.trait_link(&base.head(), scope, file, classes);
        }
        ctx
    }
}

/// Namespace accessibility for a trait: public and own-package
/// internal traits apply; private traits apply only inside their
/// defining class; protected traits apply from the defining class
/// and its subclasses *and* only through a receiver typed as the
/// enclosing class or one of its subclasses (or `super`/`this`).
fn trait_accessible(detail: &MemberDetail, defining_qname: &str, access: &AccessCtx) -> bool {
    let applies = |ns: &NamespaceView| -> bool {
        match ns.kind {
            NsKind::Public | NsKind::Custom => true,
            NsKind::Internal => ns.uri.is_empty() || ns.uri == access.pkg,
            NsKind::Private => {
                let owner = ns_uri_or(ns, defining_qname);
                ns.uri.is_empty() || access.enclosing.as_deref() == Some(owner.as_str())
            }
            NsKind::Protected | NsKind::StaticProtected => {
                let owner = ns_uri_or(ns, defining_qname);
                (ns.uri.is_empty() || access.chain.contains(&owner)) && access.protected_receiver_ok
            }
        }
    };
    detail.namespaces.is_empty() || detail.namespaces.iter().any(applies)
}

/// Namespace URI normalized for class-scoped namespaces, falling
/// back to the defining trait link's QName.
fn ns_uri_or(ns: &NamespaceView, defining_qname: &str) -> String {
    if ns.uri.is_empty() {
        norm_qname(defining_qname)
    } else {
        norm_qname(&ns.uri)
    }
}

impl Resolver {
    /// The walk mirrors `chain_has_or_unknown` (same-file links
    /// first, then the shared tables), but completeness is strict
    /// for base links: a setter may live in an unseen ancestor
    /// (split accessors), so an unresolved base keeps the caller
    /// silent instead of diagnosing read-only.
    /// `base_receiver` marks an explicit `super` access, whose
    /// protected namespace is rewritten to the base class's
    /// (`FlowAnalyzer.java:705-707,6451-6468`) regardless of the
    /// receiver's displayed static type.
    #[expect(
        clippy::too_many_arguments,
        reason = "lookup inputs are the shared store/load/call context; bundling would hide the receiver-staticness axes"
    )]
    pub(crate) fn lookup_traits(
        &self,
        ty: &str,
        name: &str,
        is_static: bool,
        scope: ScopeId,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
        base_receiver: bool,
    ) -> TraitLookup {
        let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
        let mut access = self.access_context(scope, &pkg, file, classes);
        let mut lookup = TraitLookup {
            details: Vec::new(),
            defining: None,
            complete: true,
            seen_matching: false,
            seen_get_matching: false,
            seen_any: false,
            seen_private_matching: false,
            seen_internal_matching: false,
            seen_protected_matching: false,
            protected_defining_qname: None,
            protected_receiver_mismatch: false,
            receiver_qname: None,
            first_partial: false,
        };
        let Some(first) = self.trait_link(ty, scope, file, classes) else {
            lookup.complete = false;
            return lookup;
        };
        lookup.receiver_qname = Some(first.qname.clone());
        lookup.first_partial = first.partial;
        // Class-form slot lookup reads the named class's own
        // statics; static protected members of a base class remain
        // visible there (`Holder.SP` from a subclass compiles), so
        // the receiver-type gate is instance-only.
        if !is_static {
            let receiver = norm_qname(&first.qname);
            access.protected_receiver_ok = base_receiver
                || access.enclosing.as_deref().is_none_or(|enclosing| {
                    self.receiver_in_enclosing_subtree(&receiver, scope, file, classes, enclosing)
                });
        }
        // A dynamic receiver class resolves slots dynamically
        // (`ObjectValue.isDynamic`): its own traits still type
        // intermediate chain segments, but completeness stays
        // false so final-segment diagnoses stay silent.
        let first_required = !first.is_dynamic;
        if first.is_dynamic {
            lookup.complete = false;
        }
        let mut stack: Vec<(TraitLink, bool)> = vec![(first, first_required)];
        let mut seen: HashSet<String> = HashSet::from([asc_parser::ast::TypeRef::from_printed(
            ty,
            asc_parser::lexer::Span::default(),
        )
        .head()]);
        let mut steps = 0;
        while let Some((link, required)) = stack.pop() {
            steps += 1;
            if steps > 256 {
                lookup.complete = false;
                break;
            }
            for detail in &link.details {
                record_detail(&mut lookup, &link, detail, name, is_static, &access);
            }
            let mut parents: Vec<(asc_parser::ast::TypeRef, bool)> = link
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
                let head = parent.head();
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
        let view = self.catalog_view(head, scope, classes)?;
        Some(TraitLink {
            details: view.member_details,
            base: view.base.map(|b| {
                asc_parser::ast::TypeRef::from_printed(&b, asc_parser::lexer::Span::default())
            }),
            interfaces: view
                .interfaces
                .iter()
                .map(|b| {
                    asc_parser::ast::TypeRef::from_printed(b, asc_parser::lexer::Span::default())
                })
                .collect(),
            is_dynamic: view.is_dynamic,
            short,
            qname: view.qname.clone(),
            partial: view.partial_traits,
        })
    }
}
