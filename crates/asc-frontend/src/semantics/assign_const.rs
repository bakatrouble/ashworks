//! Semantics: assignment to a const member slot
//! (`kError_AssignmentToConstVar`, 1049).
//!
//! Java's rule (`ConstantEvaluator.evaluate(SetExpressionNode)`,
//! `ConstantEvaluator.java:841-1033`): the SET-slot lookup
//! (`:927-973`) finds the const slot itself, and the const
//! branches claim it before the read-only branch —
//! defined-class (`:935-945`) and defined-function
//! (`:947-967`) typed consts first, then the const-var error
//! (`:969-971`) when the slot is imported, resolved outside the
//! innermost scope, or the assigned value is constant. Every
//! member store through a receiver outside the defining scope
//! therefore reports (1049); bare stores inside the defining
//! class report through the const binding check
//! (`check_const_assign`), and inherited bare stores through
//! [`Resolver::bare_assign_const`] here.
//!
//! Census facts: parsed classes record const data traits
//! (`member_details_of`, `inherit_provider.rs`: `is_const` with
//! get-only data shape); SWC classes record `TraitKind::Const`
//! traits (`abc_sig.rs` in flex-compiler-core, same shape).
//! The check itself lives in `assign_readonly.rs`.

use super::core::{Resolver, Use, type_head};
use super::symbols::{Diagnostic, ScopeId, Severity};
use crate::diag::AscCode;
use crate::typed::{ClassCatalog, MemberDetail};

/// A detail that is a const data slot (`is_const` with the
/// get-only data shape both census producers record: ASC
/// `member_details_of`, SWC `TraitKind::Const` in `abc_sig`).
fn const_data_shape(detail: &MemberDetail) -> bool {
    detail.is_const && detail.is_data && !detail.has_set && !detail.has_method
}

/// Const-store evidence (`ConstantEvaluator.java:969-971`): every
/// applicable detail is a const data slot. `Class`- and
/// `Function`-typed consts are excluded — Java's earlier
/// branches (`:935-967`) claim those slots first.
pub(crate) fn trait_const_store(details: &[MemberDetail]) -> bool {
    !details.is_empty()
        && details.iter().all(|detail| {
            const_data_shape(detail)
                && !detail
                    .value_type
                    .as_deref()
                    .is_some_and(|value_type| matches!(type_head(value_type), "Class" | "Function"))
        })
}

impl Resolver {
    /// Whether the class enclosing `use_` is `defining_qname` or
    /// a subclass of it (the protected-access gate: protected
    /// slots are reachable from the defining class and its
    /// subclasses, inaccessible elsewhere —
    /// `ConstantEvaluator.java:1011-1015`).
    pub(crate) fn enclosing_is_subclass_of(
        &self,
        use_: &Use,
        defining_qname: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        let Some(enc) = self.enclosing_class(use_.scope) else {
            return false;
        };
        let norm = |q: &str| q.trim_start_matches(':').replace(':', ".");
        let target = norm(defining_qname);
        let mut current = self.trait_link(&enc, use_.scope, use_.file, classes);
        for _ in 0..64 {
            let Some(link) = current else {
                return false;
            };
            if norm(&link.qname) == target {
                return true;
            }
            let Some(base) = link.base.clone() else {
                return false;
            };
            current = self.trait_link(&base, use_.scope, use_.file, classes);
        }
        false
    }

    /// Whether the receiver's static type is the enclosing class
    /// itself or one of its subclasses: walk the receiver's base
    /// chain, not the enclosing class's. A sibling subclass of the
    /// defining class is *not* in the enclosing class's subtree
    /// (reference-probed inaccessible from a subclass through an
    /// `Other`-typed receiver). Protected accessibility through a
    /// receiver requires this (`FlowAnalyzer.java:4680-4692`,
    /// `ObjectValue.java:338-339,438-444`).
    pub(crate) fn receiver_in_enclosing_subtree(
        &self,
        ty: &str,
        scope: ScopeId,
        file: usize,
        classes: Option<&dyn ClassCatalog>,
        enclosing: &str,
    ) -> bool {
        let norm = |q: &str| q.trim_start_matches(':').replace(':', ".");
        let target = norm(enclosing);
        let mut link = self.trait_link(ty, scope, file, classes);
        for _ in 0..64 {
            let Some(found) = link else {
                return false;
            };
            if norm(&found.qname) == target {
                return true;
            }
            let Some(base) = found.base.clone() else {
                return false;
            };
            link = self.trait_link(&base, scope, file, classes);
        }
        false
    }

    /// Whether a bare store naming `use_.path` inside `class_name`
    /// targets an inherited const member (`K = …` in a subclass
    /// whose base declares the const — the defining class binds
    /// it, so collecting never sees it; `ConstantEvaluator.java:
    /// 969-971` over the inherited slot).
    pub(crate) fn bare_assign_const(
        &self,
        use_: &Use,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> bool {
        let lookup = self.lookup_traits(
            class_name, &use_.path, false, use_.scope, use_.file, classes, false,
        );
        lookup.complete && trait_const_store(&lookup.details)
    }

    /// Push the const-assignment diagnostic at the use span
    /// (`ConstantEvaluator.java:971`, 1049).
    pub(crate) fn push_const_assign(&mut self, use_: &Use) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: "Illegal assignment to a variable specified as constant.".to_string(),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::AssignmentToConstVar,
        });
    }
}
