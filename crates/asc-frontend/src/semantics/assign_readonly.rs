//! Semantics: assignment to a getter-only property
//! (`kError_PropertyIsReadOnly`, 1059).
//!
//! The reference diagnostic originates in ASC, not MXML codegen:
//! `ConstantEvaluator.evaluate(SetExpressionNode)`
//! (`ConstantEvaluator.java:841-1033`) looks up the target's SET
//! slot under static semantics (`:927-973`); when no setter slot
//! exists but a GET slot does, and the slot is neither a defined
//! function nor a const (`:973-1004`), it reports
//! `Property is read-only.` Generated two-way binding reverses
//! (`rep.currentItem = _sourceFunctionReturnValue`) are ordinary
//! set expressions over the generated document class, so they are
//! covered by exactly this check — no MXML-side rule exists.
//!
//! Reachability, probed against the reference binary:
//! - direct script assignments and generated reverses alike, plain
//!   and compound (`+=` reports once);
//! - single-level receivers (`rep.currentItem`, `h.ro`) and deeper
//!   chains whose intermediate member types are known
//!   (`holder.inner.ro`); a chain ending on an `Object`/`*`/`XML`
//!   receiver stays silent (the slot lookup there is dynamic —
//!   `@{rep.currentItem.v}` compiles on the reference);
//! - untyped locals stay silent even when an initializer or a
//!   later assignment would flow-infer a concrete type
//!   (`var h = holder`, `var h = new Holder()`, assign-after —
//!   all exit 0 on the reference): the slot lookup keys on the
//!   receiver's declared static type (`:927-973`), and an absent
//!   annotation is `*` (dynamic), never the narrowed flow type;
//! - `this.ro` reports read-only alone, while a bare `ro = …`
//!   inside the defining class also reports inaccessible
//!   (`ConstantEvaluator.java:1286-1292`, the SET-token lookup
//!   failing in the instance scope before the set evaluation);
//! - split accessors stay writable: a getter in a subclass plus a
//!   setter in a known base resolves the assignment (reference
//!   exit 0), so the trait walk must see the whole base chain —
//!   an unknown ancestor keeps the check silent;
//! - `with` bodies and nested-closure `this` stay silent;
//!   increment/decrement operands are a different diagnostic
//!   (`ConstantEvaluator.java:1495-1500`) and never reach here.

use super::core::{Receiver, Resolver, Use, type_head};
use super::symbols::{BindingKind, Diagnostic, ScopeId, ScopeKind, Severity};
use crate::diag::AscCode;
use crate::type_lattice::{is_any, short_name};
use crate::typed::{ClassCatalog, MemberDetail, NsKind};
use std::collections::HashSet;

/// Trait evidence for one member name over a class chain.
struct TraitLookup {
    /// Applicable details (matching staticness and namespace),
    /// most-derived class first.
    details: Vec<MemberDetail>,
    /// Short name of the first class contributing a getter-only
    /// detail (the inaccessible-property message's static type).
    defining: Option<String>,
    /// Every base-class link resolved. Interfaces are best-effort:
    /// a class must implement them itself, so a missing interface
    /// view cannot hide a setter slot the base chain lacks.
    complete: bool,
}

/// One class-chain link's traits and parents.
struct TraitLink {
    details: Vec<MemberDetail>,
    base: Option<String>,
    interfaces: Vec<String>,
    is_dynamic: bool,
    short: String,
}

/// Receiver types whose member slots the reference resolves
/// dynamically (`Object`, `XML`, `XMLList`): assignments through
/// them never report read-only.
fn is_dynamic_type(ty: &str) -> bool {
    matches!(type_head(ty), "Object" | "XML" | "XMLList")
}

/// A detail that reads but never writes: a getter with no setter,
/// method, or data slot (`MemberDetail` shape of an ABC Getter
/// trait, `abc_sig.rs` in flex-compiler-core).
fn getter_only_shape(detail: &MemberDetail) -> bool {
    detail.has_get && !detail.has_set && !detail.has_method && !detail.is_data
}

fn trait_getter_only(details: &[MemberDetail]) -> bool {
    !details.is_empty() && details.iter().all(getter_only_shape)
}

impl Resolver {
    /// Finish-time check for one [`super::core::UseKind::AssignMember`]:
    /// resolve the receiver's static type, then report read-only
    /// when the final trait is getter-only over a complete chain.
    pub(crate) fn check_assign_member_use(
        &mut self,
        use_: &Use,
        classes: Option<&dyn ClassCatalog>,
    ) {
        if self.scope_has_with(use_.scope) {
            return;
        }
        let Some(receiver) = &use_.receiver else {
            return;
        };
        let Some((ty, is_static)) = self.receiver_base_type(receiver, use_, classes) else {
            return;
        };
        if is_dynamic_type(&ty) {
            return;
        }
        let lookup = self.lookup_traits(&ty, &use_.path, is_static, use_.scope, use_.file, classes);
        if !lookup.complete || !trait_getter_only(&lookup.details) {
            return;
        }
        self.push_read_only(use_);
    }

    /// Getter-only evidence for a bare assignment target inside
    /// `class_name` (`ro = …`): the defining class short name when
    /// the enclosing chain positively proves a getter-only trait.
    pub(crate) fn bare_assign_getter_only(
        &self,
        use_: &Use,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<String> {
        let lookup = self.lookup_traits(
            class_name, &use_.path, false, use_.scope, use_.file, classes,
        );
        if lookup.complete && trait_getter_only(&lookup.details) {
            Some(
                lookup
                    .defining
                    .unwrap_or_else(|| short_name(class_name).to_string()),
            )
        } else {
            None
        }
    }

    /// Push the read-only diagnostic at the use span
    /// (`ConstantEvaluator.java:1003`).
    pub(crate) fn push_read_only(&mut self, use_: &Use) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: "Property is read-only.".to_string(),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::PropertyIsReadOnly,
        });
    }

    /// Push the bare-target inaccessible diagnostic
    /// (`ConstantEvaluator.java:1290`): the reference reports it
    /// before the read-only error for the same store.
    pub(crate) fn push_inaccessible(&mut self, use_: &Use, defining: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!(
                "Attempted access of inaccessible property {} through a reference with static type {}.",
                use_.path, defining
            ),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::InaccessiblePropertyReference,
        });
    }

    /// `true` when any enclosing scope is a `with`/filter scope:
    /// dynamically-scoped bodies resolve members at runtime, so
    /// the reference slot lookup reports nothing there.
    fn scope_has_with(&self, mut scope: ScopeId) -> bool {
        loop {
            if self.scopes[scope.0].kind == ScopeKind::With {
                return true;
            }
            match self.scopes[scope.0].parent {
                Some(parent) => scope = parent,
                None => return false,
            }
        }
    }

    /// Static type of a receiver value: `(type head, is_static)`
    /// where `is_static` marks a class reference (`Helper.sro`),
    /// so the final trait lookup reads the static trait list.
    /// `None` for dynamic or unknowable receivers (untyped,
    /// `Object`/`XML`-typed, broken imports, nested-closure
    /// `this` — the reference resolves those through the scope
    /// set, `ConstantEvaluator.java:1035-1060`).
    fn receiver_base_type(
        &self,
        receiver: &Receiver,
        use_: &Use,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<(String, bool)> {
        match receiver {
            Receiver::This { scope, class_name } => {
                if self.fn_depth(*scope) != 1 {
                    return None;
                }
                let pkg = self.scopes[scope.0].package.clone().unwrap_or_default();
                let info = self
                    .packages
                    .get(&pkg)
                    .and_then(|symbols| symbols.classes.get(class_name))
                    .filter(|info| info.file == use_.file)?;
                if info.is_dynamic {
                    return None;
                }
                Some((class_name.clone(), false))
            }
            // `new C()` receivers (`receiver_static`): instance traits.
            Receiver::Class(name) => Some((name.clone(), false)),
            Receiver::Local { scope, name } => {
                // Explicit-import class heads (`Helper.sro = …`):
                // `local_receiver_link` gates imports on a catalog
                // it does not receive here, so resolve the class
                // name directly — the trait lookup below stays
                // silent when no such class/trait is known.
                if let Some((_, BindingKind::Import { path, .. })) =
                    self.binding_scope_of(*scope, name)
                {
                    return Some((short_name(&path).to_string(), true));
                }
                // Declared type only — never the flow-narrowed type
                // (`static_type_of`): an untyped local is `*` to the
                // slot lookup even when its initializer's type is
                // inferable (reference-probed silent above).
                let (bscope, kind) = self.binding_scope_of(*scope, name)?;
                match kind {
                    BindingKind::Class | BindingKind::Interface => Some((name.clone(), true)),
                    BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                        let ty = self.decl_types.get(&(bscope, name.clone()))?;
                        let head = type_head(ty).to_string();
                        if is_any(ty) || ty == "void" || is_dynamic_type(&head) {
                            None
                        } else {
                            Some((head, false))
                        }
                    }
                    _ => None,
                }
            }
            Receiver::Member { scope, base, name } => {
                let (ty, is_static) = self.receiver_base_type(base, use_, classes)?;
                if is_dynamic_type(&ty) {
                    return None;
                }
                let lookup = self.lookup_traits(&ty, name, is_static, *scope, use_.file, classes);
                let value_type = lookup
                    .details
                    .iter()
                    .find_map(|d| d.value_type.clone().filter(|v| !v.is_empty()))?;
                let head = type_head(&value_type).to_string();
                if is_any(&head) || value_type == "void" || is_dynamic_type(&head) {
                    None
                } else {
                    Some((head, false))
                }
            }
        }
    }

    /// Applicable trait details for `name` on `ty`'s chain.
    /// The walk mirrors `chain_has_or_unknown` (same-file links
    /// first, then the shared tables), but completeness is strict
    /// for base links: a setter may live in an unseen ancestor
    /// (split accessors), so an unresolved base keeps the caller
    /// silent instead of diagnosing read-only.
    fn lookup_traits(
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
