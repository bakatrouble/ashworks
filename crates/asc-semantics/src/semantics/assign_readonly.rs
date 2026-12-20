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
//!   and compound (compound const/read-only/function stores report
//!   once; slot-null compounds report load+store — watch42);
//! - slot-null stores on known non-dynamic receivers report
//!   possibly-undefined (`:1006-1016`), or inaccessible when the
//!   name exists at this staticness under an inapplicable
//!   private/internal namespace (`hasNameUnqualified` witness):
//!   static traits through instances, instance traits through
//!   the class form, absent names. Class-form lookup sees only
//!   the named class's own statics (plus the `Function` traits
//!   for the const fallback). Compound targets also record the
//!   GET side (watch42: `collect_assign.rs`); the load check is
//!   `assign_load.rs`'s slot walk over the same lookup;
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
//!   (`:935-967`, 1188/1168) when null-initialized and stay
//!   silent otherwise (reference-probed, watch42); method traits
//!   report the defined-function error (`:947-967,980-998`);
//! - class-form receivers (`String.length = …`) additionally
//!   resolve through the `Function` class traits: class objects
//!   are functions, and `length` is a const slot there
//!   (reference-probed), while instance traits of the named
//!   class itself stay invisible through the class form
//!   (`Holder.K = …` is possibly-undefined in the reference).

use super::assign_const::{trait_const_store, trait_defined_const_store, trait_function_store};
use super::assign_lookup::{TraitLookup, getter_only_shape};
use super::core::{Receiver, Resolver, Use, UseKind};
use super::receiver::base_receiver;
use super::symbols::{Diagnostic, ScopeId, ScopeKind, Severity};
use crate::type_lattice::short_name;
use crate::typed::{ClassCatalog, MemberDetail};
use ash_asc_parser::diag::AscCode;

/// Receiver types whose member slots the reference resolves
/// dynamically (`Object`, `XML`, `XMLList`): assignments through
/// them never report read-only.
pub(crate) fn is_dynamic_type(ty: &str) -> bool {
    let ty = ash_asc_parser::ast::TypeRef::from_printed(ty, ash_asc_parser::lexer::Span::default());
    ty.head_is("Object") || ty.head_is("XML") || ty.head_is("XMLList")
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

pub(crate) fn trait_getter_only(details: &[MemberDetail]) -> bool {
    !details.is_empty() && details.iter().all(getter_only_shape)
}

/// Increment-operand invalidity (`ConstantEvaluator.java:1495-1500`):
/// a GET slot exists, is no variable (data) slot, and has no SET
/// slot — every applicable detail is getter-only-shaped or a
/// method, with no setter and no data trait.
pub(crate) fn increment_invalid(details: &[MemberDetail]) -> bool {
    !details.is_empty()
        && details
            .iter()
            .all(|d| !d.has_set && !d.is_data && (getter_only_shape(d) || d.has_method))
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
        let lookup = self.lookup_traits(
            &ty,
            &use_.path,
            is_static,
            use_.scope,
            use_.file,
            classes,
            base_receiver(receiver),
        );
        // Defined-class/defined-function const slots claim the
        // store first (`ConstantEvaluator.java:935-967`):
        // null-initialized `Class`/`Function` consts only
        // (reference-probed; other initializers stay silent).
        if lookup.complete
            && let Some(kind) = trait_defined_const_store(&lookup.details)
        {
            self.push_defined_const(use_, kind);
            return;
        }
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
                "Function", &use_.path, false, use_.scope, use_.file, classes, false,
            );
            if fallback.complete && trait_const_store(&fallback.details) {
                self.push_const_assign(use_);
                return;
            }
            // A `Function` method store through the class form
            // (class objects are functions, ibid.).
            if fallback.complete && trait_function_store(&fallback.details) {
                self.push_function_assign(use_);
                return;
            }
        }
        // Defined-function slots (`ConstantEvaluator.java:
        // 947-967` SET slot, `:980-998` GET slot with no setter):
        // method names through instance/class/`super`/`this`
        // receivers alike (reference-probed).
        if lookup.complete && trait_function_store(&lookup.details) {
            self.push_function_assign(use_);
            return;
        }
        if lookup.complete && trait_getter_only(&lookup.details) {
            self.push_read_only(use_);
            return;
        }
        // Slot-null branch (`ConstantEvaluator.java:1006-1016`):
        // skipped only for a direct `this` receiver: its
        // explicit-`this` load use (`MemberAccess`) owns slot-null
        // there on both sides. Deeper `this.` chains own their
        // final segment here (the GET side is the recorded load).
        let direct_this = matches!(receiver, Receiver::This { .. });
        if !direct_this && lookup.complete && !lookup.first_partial && lookup.details.is_empty() {
            let display = receiver_display(is_static, &lookup, &ty);
            let protected_inaccessible = lookup.seen_protected_matching
                && (lookup.protected_receiver_mismatch
                    || lookup
                        .protected_defining_qname
                        .as_deref()
                        .is_some_and(|defining| {
                            !self.enclosing_is_subclass_of(use_, defining, classes)
                        }));
            if lookup.seen_private_matching
                || lookup.seen_internal_matching
                || protected_inaccessible
            {
                self.push_inaccessible(use_, &display);
            } else if !lookup.seen_matching {
                // Absent and mismatched-staticness names alike:
                // direct-`this` chains never reach here (their
                // `MemberAccess` load use owns the diagnosis).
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
            class_name, &use_.path, false, use_.scope, use_.file, classes, false,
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

    /// Finish-time check for `++`/`--` operands
    /// (`ConstantEvaluator.java:1453-1500`): a GET slot that is
    /// not a variable slot (getter-only or method) with no SET
    /// slot reports the invalid-increment error. Member operands
    /// share the load/store trait walk; bare operands resolve
    /// against the enclosing class (locals stay silent).
    pub(crate) fn check_increment_use(&mut self, use_: &Use, classes: Option<&dyn ClassCatalog>) {
        if self.scope_has_with(use_.scope) {
            return;
        }
        let dec = use_.kind == UseKind::DecrementOperand;
        if let Some(receiver) = &use_.receiver {
            let Some((ty, is_static)) = self.receiver_base_type(receiver, use_, classes) else {
                return;
            };
            if !is_static && is_dynamic_type(&ty) {
                return;
            }
            let lookup = self.lookup_traits(
                &ty,
                &use_.path,
                is_static,
                use_.scope,
                use_.file,
                classes,
                base_receiver(receiver),
            );
            if lookup.complete && !lookup.first_partial && increment_invalid(&lookup.details) {
                self.push_increment_invalid(use_, dec);
            }
            return;
        }
        if self.resolve_name_real(use_.scope, &use_.path)
            && !self.is_class_member_fn(use_.scope, &use_.path)
        {
            return;
        }
        if let Some(class) = self.enclosing_class(use_.scope)
            && (self
                .bare_assign_getter_only(use_, &class, classes)
                .is_some()
                || self.bare_assign_function(use_, &class, classes).is_some())
        {
            self.push_increment_invalid(use_, dec);
        }
    }

    fn push_increment_invalid(&mut self, use_: &Use, dec: bool) {
        let (message, code) = if dec {
            (
                "Decrement operand is invalid.".to_string(),
                AscCode::InvalidDecrementOperand,
            )
        } else {
            (
                "Increment operand is invalid.".to_string(),
                AscCode::InvalidIncrementOperand,
            )
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message,
            span: use_.span,
            severity: Severity::Error,
            code,
        });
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
}
