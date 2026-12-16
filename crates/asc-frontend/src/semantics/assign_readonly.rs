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
//! - slot-null stores on known non-dynamic receivers report
//!   possibly-undefined (`:1006-1016`), or inaccessible when the
//!   name exists at this staticness under an inapplicable
//!   private/internal namespace (`hasNameUnqualified` witness):
//!   static traits through instances, instance traits through
//!   the class form, absent names. Class-form lookup sees only
//!   the named class's own statics (plus the `Function` traits
//!   for the const fallback). Loads of general receivers are
//!   not recorded uses in this pass (only explicit-`this`
//!   loads and method calls are), so the load side of the same
//!   Java branches (`GetExpressionNode.java:800-820`) stays
//!   silent here — probed and documented, stores only;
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
//!   (`ConstantEvaluator.java:1495-1500`) and never reach here —
//!   on a const member the increment path is silent in the
//!   reference too (the GET slot is a `VariableSlot`, `:1497`),
//!   and the port records no store use for it either;
//! - const data slots report `kError_AssignmentToConstVar`
//!   (1049) instead: the SET slot *is* the const slot, checked
//!   before the read-only branch (`:969-971`, ahead of
//!   `:973-1004`). `Class`-/`Function`-typed consts take the
//!   earlier defined-class/defined-function branches
//!   (`:935-967`) and never reach the const-var branch, so they
//!   stay silent here (the assignment-to-function residual);
//! - class-form receivers (`String.length = …`) additionally
//!   resolve through the `Function` class traits: class objects
//!   are functions, and `length` is a const slot there
//!   (reference-probed), while instance traits of the named
//!   class itself stay invisible through the class form
//!   (`Holder.K = …` is possibly-undefined in the reference).

use super::assign_const::trait_const_store;
use super::assign_lookup::{TraitLookup, getter_only_shape};
use super::core::{Receiver, Resolver, Use, type_head};
use super::symbols::{BindingKind, Diagnostic, ScopeId, ScopeKind, Severity};
use crate::diag::AscCode;
use crate::type_lattice::{is_any, short_name};
use crate::typed::{ClassCatalog, MemberDetail};

/// Receiver types whose member slots the reference resolves
/// dynamically (`Object`, `XML`, `XMLList`): assignments through
/// them never report read-only.
pub(crate) fn is_dynamic_type(ty: &str) -> bool {
    matches!(type_head(ty), "Object" | "XML" | "XMLList")
}

/// Static-type display for the slot-null diagnostics: the
/// reference prints `Class` for class-form receivers and the
/// colon-form QName (`helpers:Holder`) for instance receivers
/// (`ConstantEvaluator.java:1013-1015` type names).
pub(crate) fn receiver_display(is_static: bool, lookup: &TraitLookup, ty: &str) -> String {
    if is_static {
        return "Class".to_string();
    }
    let qname = lookup.receiver_qname.as_deref().unwrap_or(ty);
    let qname = qname.trim_start_matches(':');
    match qname.rfind('.') {
        Some(i) => format!("{}:{}", &qname[..i], &qname[i + 1..]),
        None => qname.to_string(),
    }
}

/// Whether a receiver chain is headed by an explicit `this`
/// (through plain member segments).
fn receiver_is_this(receiver: &Receiver) -> bool {
    match receiver {
        Receiver::This { .. } => true,
        Receiver::Member { base, .. } => receiver_is_this(base),
        _ => false,
    }
}

pub(crate) fn trait_getter_only(details: &[MemberDetail]) -> bool {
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
        // Instance receivers on dynamic heads resolve slots
        // dynamically; a *class-form* receiver (`Object.length`)
        // still resolves static slots (and the `Function`
        // fallback below), so the bail is instance-only.
        if !is_static && is_dynamic_type(&ty) {
            return;
        }
        let lookup = self.lookup_traits(&ty, &use_.path, is_static, use_.scope, use_.file, classes);
        // Const slots report before the read-only branch
        // (`ConstantEvaluator.java:969-971` ahead of `:973-1004`):
        // the SET slot lookup finds the const slot itself.
        if lookup.complete && trait_const_store(&lookup.details) {
            self.push_const_assign(use_);
            return;
        }
        if is_static && lookup.complete {
            // Class objects are functions: a name with no static
            // slot on the named class resolves through the
            // `Function` class traits (`Function.length` /
            // `String.length` const slots, reference-probed).
            let fallback = self.lookup_traits(
                "Function", &use_.path, false, use_.scope, use_.file, classes,
            );
            if fallback.complete && trait_const_store(&fallback.details) {
                self.push_const_assign(use_);
                return;
            }
        }
        if lookup.complete && trait_getter_only(&lookup.details) {
            self.push_read_only(use_);
            return;
        }
        // Slot-null branch (`ConstantEvaluator.java:1006-1016`):
        // skipped for `this`-headed chains: their explicit-`this`
        // load use (`MemberAccess`) owns slot-null on both sides.
        if !receiver_is_this(receiver)
            && lookup.complete
            && !lookup.first_partial
            && lookup.details.is_empty()
        {
            let display = receiver_display(is_static, &lookup, &ty);
            let protected_inaccessible = lookup.seen_protected_matching
                && lookup
                    .protected_defining_qname
                    .as_deref()
                    .is_some_and(|defining| {
                        !self.enclosing_is_subclass_of(use_, defining, classes)
                    });
            if lookup.seen_private_matching
                || lookup.seen_internal_matching
                || protected_inaccessible
            {
                self.push_inaccessible(use_, &display);
            } else if !(lookup.seen_matching || receiver_is_this(receiver) && !lookup.seen_any) {
                // Absent names on a `this`-headed chain are
                // already diagnosed by the explicit-`this` load
                // check (`MemberAccess` uses, counts preserved);
                // mismatched-staticness names are not.
                self.push_undefined_member(use_, &display);
            }
        }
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

    /// Push the possibly-undefined-property diagnostic for a
    /// slot-null store (`ConstantEvaluator.java:1015`, 1119 —
    /// same code family as the load-side
    /// `StrictUndefinedProperty` phrasing in `checks.rs`).
    pub(crate) fn push_undefined_member(&mut self, use_: &Use, display: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!(
                "Access of possibly undefined property {} through a reference with static type {}.",
                use_.path, display
            ),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::StrictUndefinedProperty,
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
    pub(crate) fn scope_has_with(&self, mut scope: ScopeId) -> bool {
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
    pub(crate) fn receiver_base_type(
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
            // `new C()` and cast receivers: instance traits.
            Receiver::Class(name) | Receiver::Cast(name) => Some((name.clone(), false)),
            Receiver::StaticClass(name) => Some((name.clone(), true)),
            Receiver::Super { scope, class_name } => {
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
                let base = info.base.clone()?;
                let head = type_head(&base).to_string();
                if is_any(&head) || head == "void" || is_dynamic_type(&head) {
                    None
                } else {
                    Some((head, false))
                }
            }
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
                    // Playerglobal builtin class heads (`Number.MAX_VALUE`,
                    // `String.length`): the catalog is the only witness
                    // that the builtin name is a class at all.
                    BindingKind::Builtin => {
                        let pkg = self.scopes[scope.0].package.clone();
                        classes?.resolve_class(pkg.as_deref(), name)?;
                        Some((name.clone(), true))
                    }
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
}
