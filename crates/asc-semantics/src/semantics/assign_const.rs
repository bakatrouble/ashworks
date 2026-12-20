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

use super::core::{Resolver, Use, UseKind};
use super::symbols::{BindingKind, Diagnostic, ScopeId, Severity};
use crate::typed::{ClassCatalog, MemberDetail};
use ash_asc_parser::ast::{Expr, VarBinding};
use ash_asc_parser::diag::AscCode;
use ash_asc_parser::lexer::Span;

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
                && !detail.value_type.as_deref().is_some_and(|value_type| {
                    let ty =
                        ash_asc_parser::ast::TypeRef::from_printed(value_type, Span::default());
                    ty.head_is("Class") || ty.head_is("Function")
                })
        })
}

/// Defined-function store evidence (`ConstantEvaluator.java:
/// 947-967` SET slot is the defined function, and `:980-998` GET
/// slot is a defined function with no setter): every applicable
/// detail is a method trait (no data slot, no setter pair).
pub(crate) fn trait_function_store(details: &[MemberDetail]) -> bool {
    !details.is_empty()
        && details
            .iter()
            .all(|detail| detail.has_method && !detail.has_set && !detail.is_data)
}

/// Which defined const branch claims a slot (`:935-967`):
/// `Function`-typed consts report the defined-function error
/// (1168), `Class`-typed consts the defined-class error (1188) —
/// but only for null-initialized slots (reference-probed:
/// function-/method-initialized `Function` consts and
/// class-initialized `Class` consts stay silent on stores).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefinedConst {
    Function,
    Class,
}

/// Defined-const store evidence: every applicable detail is a
/// null-initialized const data slot of one defined kind.
pub(crate) fn trait_defined_const_store(details: &[MemberDetail]) -> Option<DefinedConst> {
    if details.is_empty() || !details.iter().all(|d| const_data_shape(d) && d.init_null) {
        return None;
    }
    let kinds: Vec<Option<DefinedConst>> = details
        .iter()
        .map(|detail| {
            let ty = detail
                .value_type
                .as_deref()
                .map(|v| ash_asc_parser::ast::TypeRef::from_printed(v, Span::default()));
            match ty {
                Some(ty) if ty.head_is("Function") => Some(DefinedConst::Function),
                Some(ty) if ty.head_is("Class") => Some(DefinedConst::Class),
                _ => None,
            }
        })
        .collect();
    let first = kinds.first().copied().flatten()?;
    kinds
        .iter()
        .all(|kind| *kind == Some(first))
        .then_some(first)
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
            current = self.trait_link(&base.head(), use_.scope, use_.file, classes);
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
            link = self.trait_link(&base.head(), scope, file, classes);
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

    /// Bare-store evidence for a defined function of the enclosing
    /// class (`meth = …`): the enclosing class's display name when
    /// the trait walk positively proves a method-only trait
    /// (`ConstantEvaluator.java:947-967,980-998` over the inherited
    /// slot, paired with the inaccessible instance-scope error at
    /// `:1286-1292` by the caller).
    pub(crate) fn bare_assign_function(
        &self,
        use_: &Use,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<String> {
        let lookup = self.lookup_traits(
            class_name, &use_.path, false, use_.scope, use_.file, classes, false,
        );
        if lookup.complete && trait_function_store(&lookup.details) {
            Some(super::assign_readonly::receiver_display(
                false, &lookup, class_name,
            ))
        } else {
            None
        }
    }

    /// Bare-store evidence for an inherited defined const
    /// (`FF = …` in a subclass over a null-initialized base
    /// `Function` const, `:947-967`).
    pub(crate) fn bare_assign_defined_const(
        &self,
        use_: &Use,
        class_name: &str,
        classes: Option<&dyn ClassCatalog>,
    ) -> Option<DefinedConst> {
        let lookup = self.lookup_traits(
            class_name, &use_.path, false, use_.scope, use_.file, classes, false,
        );
        if lookup.complete {
            trait_defined_const_store(&lookup.details)
        } else {
            None
        }
    }

    /// Null-initialized `Class`/`Function` const declaration
    /// (`ConstantEvaluator.java:935-967` over the declaration's
    /// synthetic assignment — the binding-name span,
    /// reference-probed): record the gate for later stores and
    /// report 1168/1188 here.
    pub(crate) fn note_const_null_decl(
        &mut self,
        file: usize,
        target: ScopeId,
        binding: &VarBinding,
        _init: &Expr,
    ) {
        self.const_null_inits.insert((target, binding.name));
        let declared = binding.ty.as_ref();
        if declared.is_some_and(|ty| ty.head_is("Function")) {
            self.push_function_assign_at(file, binding.span, &binding.name);
        } else if declared.is_some_and(|ty| ty.head_is("Class")) {
            self.push_class_assign_at(file, binding.span, &binding.name);
        }
    }

    /// Error when assigning to a `const` binding (collect-time).
    /// `Class`-/`Function`-typed consts take the defined branches
    /// (`:935-967`): silent except null-initialized bindings
    /// (1168/1188); everything else reports 1049 (`:969-971`).
    pub(crate) fn check_const_assign(
        &mut self,
        file: usize,
        scope: ScopeId,
        name: ash_ids::Symbol,
        span: Span,
    ) {
        let Some((bscope, kind)) = self.binding_scope_of(scope, name.as_str()) else {
            return;
        };
        if kind != BindingKind::Const {
            return;
        }
        let declared = self.decl_types.get(&(bscope, name));
        let declared_is = |want: &str| declared.is_some_and(|ty| ty.head_is(want));
        let null_init = self.const_null_inits.contains(&(bscope, name));
        let use_ = Use {
            path: name.to_string(),
            span,
            scope,
            kind: UseKind::AssignTarget,
            receiver: None,
            node: None,
            file,
        };
        if null_init && declared_is("Function") {
            self.push_function_assign(&use_);
        } else if null_init && declared_is("Class") {
            self.push_class_assign(&use_);
        } else if declared_is("Function") || declared_is("Class") {
        } else {
            self.push_const_assign(&use_);
        }
    }

    /// Push the assignment-to-defined-function diagnostic
    /// (`ConstantEvaluator.java:965,997`, 1168).
    pub(crate) fn push_function_assign(&mut self, use_: &Use) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!("Illegal assignment to function {}.", use_.path),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::AssignmentToDefinedFunction,
        });
    }

    /// Push the assignment-to-defined-function diagnostic at an
    /// explicit span (binding-name declaration sites).
    pub(crate) fn push_function_assign_at(
        &mut self,
        file: usize,
        span: ash_asc_parser::lexer::Span,
        name: &str,
    ) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("Illegal assignment to function {name}."),
            span,
            severity: Severity::Error,
            code: AscCode::AssignmentToDefinedFunction,
        });
    }

    /// Push the assignment-to-defined-class diagnostic
    /// (`ConstantEvaluator.java:943`, 1188).
    pub(crate) fn push_class_assign(&mut self, use_: &Use) {
        self.diagnostics.push(Diagnostic {
            path: self.files[use_.file].clone(),
            message: format!("Illegal assignment to class {}.", use_.path),
            span: use_.span,
            severity: Severity::Error,
            code: AscCode::AssignmentToDefinedClass,
        });
    }

    /// Push the assignment-to-defined-class diagnostic at an
    /// explicit span (binding-name declaration sites).
    pub(crate) fn push_class_assign_at(
        &mut self,
        file: usize,
        span: ash_asc_parser::lexer::Span,
        name: &str,
    ) {
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message: format!("Illegal assignment to class {name}."),
            span,
            severity: Severity::Error,
            code: AscCode::AssignmentToDefinedClass,
        });
    }

    /// Push the defined-const diagnostic for one store
    /// (`ConstantEvaluator.java:935-967`).
    pub(crate) fn push_defined_const(&mut self, use_: &Use, kind: DefinedConst) {
        match kind {
            DefinedConst::Function => self.push_function_assign(use_),
            DefinedConst::Class => self.push_class_assign(use_),
        }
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
