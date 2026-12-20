//! Semantics: member loads and method calls (`ConstantEvaluator.java:800-820`
//! GET-branch slot check, `:525-575` call check).
//!
//! Same slot lookup as the store side (`assign_lookup.rs`): the trait
//! walk records matching/private/internal/protected witnesses over the
//! receiver's declared static type and staticness. A complete,
//! non-partial walk with no applicable detail reports inaccessible
//! when the name exists at this staticness (or a matching-namespace
//! witness exists), otherwise possibly-undefined property/method.
//! Dynamic and partial (synthesized `.mxml`) receivers stay silent.

use super::assign_readonly::{is_dynamic_type, receiver_display};
use super::core::{Resolver, Use, UseKind};
use super::receiver::base_receiver;
use super::symbols::{Diagnostic, Severity};
use crate::type_lattice::is_any;
use crate::typed::{ClassCatalog, MemberDetail};
use ash_asc_parser::diag::AscCode;

/// A trait whose type makes a call expression succeed
/// (`ConstantEvaluator.java:531-541`: methods and getter/field
/// values of type Function/Class/Object/noType; untyped slots are
/// noType).
fn callable_shape(detail: &MemberDetail) -> bool {
    if detail.has_method {
        return true;
    }
    detail.value_type.as_deref().is_none_or(|value_type| {
        let ty = ash_asc_parser::ast::TypeRef::from_printed(
            value_type,
            ash_asc_parser::lexer::Span::default(),
        );
        ty.head_is("Function")
            || ty.head_is("Class")
            || ty.head_is("Object")
            || ty.head_is("*")
            || value_type == "*"
            || is_any(value_type)
    })
}

impl Resolver {
    /// Finish-time check for [`UseKind::LoadMember`], [`UseKind::MethodCall`],
    /// and [`UseKind::MemberAccess`].
    pub(crate) fn check_member_load_use(&mut self, use_: &Use, classes: Option<&dyn ClassCatalog>) {
        if self.scope_has_with(use_.scope) {
            return;
        }
        let Some(receiver) = &use_.receiver else {
            return;
        };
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
        if !lookup.complete || lookup.first_partial {
            return;
        }
        // Plain-store targets (`this.x = …`): an applicable setter
        // trait satisfies the store with no GET slot
        // (`ConstantEvaluator.java:927-973` SET lookup), so
        // setter-only traits (`this.mxmlContent = …`) stay silent
        // here; reads and compound stores keep the GET check below.
        if use_.kind == UseKind::StoreMemberAccess && lookup.details.iter().any(|d| d.has_set) {
            return;
        }
        let display = receiver_display(is_static, &lookup, &ty);
        // GET-side applicability: setter-only traits have no GET
        // slot (`ConstantEvaluator.java:800-820`), so they witness
        // nothing for loads/calls (stores keep the unfiltered set).
        let get_details: Vec<&MemberDetail> = lookup
            .details
            .iter()
            .filter(|d| d.has_get || d.has_method || d.is_data)
            .collect();
        let seen_get = !get_details.is_empty();
        if use_.kind == UseKind::MethodCall {
            if get_details.iter().any(|d| callable_shape(d)) {
                return;
            }
            let witness = lookup.seen_private_matching
                || lookup.seen_internal_matching
                || lookup.seen_protected_matching;
            if witness || lookup.seen_get_matching {
                self.push_inaccessible_method(use_, &display);
            } else {
                self.push_undefined_method(use_, &display);
            }
            return;
        }
        if seen_get {
            return;
        }
        let witness = lookup.seen_private_matching
            || lookup.seen_internal_matching
            || lookup.seen_protected_matching;
        if witness {
            self.push_inaccessible(use_, &display);
        } else if !lookup.seen_get_matching {
            self.push_undefined_member(use_, &display);
        }
    }

    fn push_undefined_method(&mut self, use_: &Use, display: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!(
                "Call to a possibly undefined method {} through a reference with static type {}.",
                use_.path, display
            ),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::UndefinedMethod,
        });
    }

    fn push_inaccessible_method(&mut self, use_: &Use, display: &str) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!(
                "Attempted access of inaccessible method {} through a reference with static type {}.",
                use_.path, display
            ),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::InaccessibleMethodReference,
        });
    }
}
