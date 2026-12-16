//! Definition-conflict diagnostics, collected during the
//! walk and emitted at the `Conflict` stage (after header
//! errors, before signature errors; any conflict suppresses
//! all later stages in every unit — all probed against the
//! binary SDK 4.16.1 `ASDoc`). The Java home is the
//! `FlowAnalyzer` definition binding (`FlowAnalyzer.java:
//! 3408,3446` locals/globals, `:3780-3870` functions,
//! `:3033` interface vars) with texts in
//! `ErrorConstants.java:199,226,241,243,336,347` and
//! `compiler_en.properties:113` (multiple constructors).
//!
//! The port's `asc-frontend` semantics implements only part
//! of this matrix (member var/function duplicates at package
//! and class scope) and diverges elsewhere (static+instance
//! clashes error there but are clean in the reference;
//! locals, rest collisions, interface vars, ctor-name misuse
//! and accessor-type mismatches are missing), and its
//! `Binding` carries no staticness/type/const facts — so the
//! checks live here in the staged checker, which already
//! tracks those facts during the ASDoc surface walk.

use std::cell::RefCell;
use std::collections::HashMap;

use asc_frontend::ast::{Attrs, Param, TypeExpression, VarBinding};
use asc_frontend::lexer::Span;

use crate::surface::{RefStage, Surface, SurfaceRef};

/// `kError_DuplicateFunction` text.
pub(crate) const DUP_FUNCTION_MSG: &str = "Duplicate function definition.";
/// `kError_IncompatibleOverride` text.
const INCOMPATIBLE_MSG: &str = "Incompatible override.";
/// Accessor/method kind mismatch text (probed).
const ACCESSOR_TYPES_MSG: &str = "Accessor types must match.";
/// `kError_VarInInterface` text.
pub(crate) const VAR_IN_INTERFACE_MSG: &str =
    "Variable declarations are not permitted in interfaces.";
/// Member named as its class outside instance-function form.
const CTOR_INSTANCE_MSG: &str = "Constructor functions must be instance methods.";
/// Getter/setter named as its class.
const CTOR_ACCESSOR_MSG: &str = "A constructor cannot be a getter or setter method.";
/// Typed getter named as its class (instance frame only).
const CTOR_RETURN_MSG: &str = "A constructor cannot specify a return type.";
/// Second constructor in one class; the leading `\u{1}`
/// selects the reference's colon-suffixed header format
/// (`SyntaxTreeEvaluator` positions, see `diag`).
const MULTI_CTOR_MSG: &str = "\u{1}Multiple constructor definitions found. Constructor may not be defined in <Script/> code.";
/// Interface redefinition internal errors (probed ×2).
pub(crate) const FA_SLOT_MSG: &str = "internal error in FA::InterfaceDefinitionNode has no slot";

pub(crate) fn conflict_body(name: &str) -> String {
    format!("A conflict exists with definition {name} in namespace internal.")
}

/// Emit one unconditional `Conflict`-stage diagnostic.
pub(crate) fn conflict_ref(surface: &mut Surface, offset: usize, body: String) {
    let mut reference = SurfaceRef::new(RefStage::Conflict, Vec::new(), vec![(offset, body)]);
    reference.unconditional = true;
    surface.refs.push(reference);
}

/// Whether an attribute list carries `static`.
#[must_use]
pub(crate) fn is_static(attrs: &Attrs) -> bool {
    attrs.iter().any(|attr| attr == "static")
}

/// Member function shape for duplicate checks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberFnKind {
    Method,
    Getter,
    Setter,
}

#[derive(Clone, Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent member-kind flags (var/method/getter/setter/ctor)"
)]
struct MemberKinds {
    var_: bool,
    method: bool,
    getter: bool,
    setter: bool,
    ctor: bool,
    setter_span: Option<usize>,
}

impl MemberKinds {
    fn any(&self) -> bool {
        self.var_ || self.method || self.getter || self.setter || self.ctor
    }
}

/// Per-class duplicate-definition tracking, split by frame
/// (instance vs static — same-name members across frames are
/// clean, probed). `class_leaf` is the enclosing class name
/// for the constructor-name rules, `None` for interfaces.
#[derive(Default)]
pub(crate) struct MemberFrame {
    entries: HashMap<(String, bool), MemberKinds>,
}

impl MemberFrame {
    /// One `var`/`const` member binding.
    pub(crate) fn var_binding(
        &mut self,
        surface: &mut Surface,
        name: &str,
        offset: usize,
        is_static: bool,
        class_leaf: Option<&str>,
    ) {
        let entry = self
            .entries
            .entry((name.to_string(), is_static))
            .or_default();
        if class_leaf == Some(name) && !is_static {
            conflict_ref(surface, offset, CTOR_INSTANCE_MSG.to_string());
            entry.var_ = true;
            return;
        }
        if entry.any() {
            conflict_ref(surface, offset, conflict_body(name));
        }
        entry.var_ = true;
    }

    /// One method/getter/setter member definition.
    #[allow(
        clippy::too_many_arguments,
        reason = "member facts (kind/static/span/return) threaded explicitly"
    )]
    pub(crate) fn function_member(
        &mut self,
        surface: &mut Surface,
        kind: MemberFnKind,
        name: &str,
        offset: usize,
        is_static: bool,
        class_leaf: Option<&str>,
        has_return: bool,
    ) {
        if class_leaf == Some(name)
            && self.ctor_named_member(surface, kind, name, offset, is_static, has_return)
        {
            return;
        }
        let entry = self
            .entries
            .entry((name.to_string(), is_static))
            .or_default();
        if is_static {
            // Class-frame definitions collide by name alone.
            if entry.any() {
                conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
            }
        } else {
            match kind {
                MemberFnKind::Method => {
                    if entry.var_ || entry.getter {
                        conflict_ref(surface, offset, INCOMPATIBLE_MSG.to_string());
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    } else if entry.method {
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    } else if entry.setter {
                        let at = entry.setter_span.unwrap_or(offset);
                        conflict_ref(surface, at, ACCESSOR_TYPES_MSG.to_string());
                    }
                }
                MemberFnKind::Getter => {
                    if entry.var_ {
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    } else if entry.method {
                        conflict_ref(surface, offset, INCOMPATIBLE_MSG.to_string());
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    } else if entry.getter {
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    }
                }
                MemberFnKind::Setter => {
                    if entry.var_ {
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    } else if entry.method {
                        conflict_ref(surface, offset, ACCESSOR_TYPES_MSG.to_string());
                    } else if entry.setter {
                        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
                    }
                }
            }
        }
        register_kind(entry, kind, offset);
    }

    /// Constructor-name misuse for a member named exactly as
    /// its class (probed matrix); always handled (`true`).
    #[allow(
        clippy::too_many_arguments,
        reason = "member facts (kind/static/span/return) threaded explicitly"
    )]
    fn ctor_named_member(
        &mut self,
        surface: &mut Surface,
        kind: MemberFnKind,
        name: &str,
        offset: usize,
        is_static: bool,
        has_return: bool,
    ) -> bool {
        match kind {
            MemberFnKind::Method => {
                if is_static {
                    conflict_ref(surface, offset, CTOR_INSTANCE_MSG.to_string());
                    return true;
                }
                let entry = self
                    .entries
                    .entry((name.to_string(), is_static))
                    .or_default();
                if entry.ctor {
                    conflict_ref(surface, offset, MULTI_CTOR_MSG.to_string());
                } else {
                    entry.ctor = true;
                }
                true
            }
            MemberFnKind::Getter | MemberFnKind::Setter => {
                if is_static {
                    conflict_ref(surface, offset, CTOR_INSTANCE_MSG.to_string());
                    conflict_ref(surface, offset, CTOR_ACCESSOR_MSG.to_string());
                } else {
                    conflict_ref(surface, offset, CTOR_ACCESSOR_MSG.to_string());
                    // Setters never count as specifying a return
                    // type (probed, even with `:void`).
                    if kind == MemberFnKind::Getter && has_return {
                        conflict_ref(surface, offset, CTOR_RETURN_MSG.to_string());
                    }
                }
                let entry = self
                    .entries
                    .entry((name.to_string(), is_static))
                    .or_default();
                register_kind(entry, kind, offset);
                true
            }
        }
    }
}

fn register_kind(entry: &mut MemberKinds, kind: MemberFnKind, offset: usize) {
    match kind {
        MemberFnKind::Method => entry.method = true,
        MemberFnKind::Getter => entry.getter = true,
        MemberFnKind::Setter => {
            entry.setter = true;
            if entry.setter_span.is_none() {
                entry.setter_span = Some(offset);
            }
        }
    }
}

/// Function-scope original slot facts for definition-conflict
/// checks (`FlowAnalyzer.java:3425-3446`): concrete declared
/// type (parameters seed the map; catch parameters do not —
/// probed clean against same-name catch locals).
pub(crate) struct SlotInfo {
    pub ty: Option<String>,
    pub is_const: bool,
}

fn concrete_ty(ty: Option<&TypeExpression>) -> Option<String> {
    ty.and_then(|ty| {
        if ty.base == "*" {
            None
        } else {
            Some(ty.qualified())
        }
    })
}

/// Seed slot facts from a parameter list: first declaration
/// of each name wins.
pub(crate) fn seed_param_slots(params: &[Param], slots: &mut HashMap<String, SlotInfo>) {
    for param in params {
        slots.entry(param.name.clone()).or_insert(SlotInfo {
            ty: concrete_ty(param.ty.as_ref()),
            is_const: false,
        });
    }
}

/// Emit the definition-conflict error for one function-local
/// binding whose original slot is const or has a conflicting
/// concrete type; first declarations record their slot facts.
pub(crate) fn local_conflict_check(
    surface: &mut Surface,
    is_const: bool,
    binding: &VarBinding,
    slots: &RefCell<HashMap<String, SlotInfo>>,
) {
    let current_ty = concrete_ty(binding.ty.as_ref());
    let mut slots = slots.borrow_mut();
    if let Some(original) = slots.get(&binding.name) {
        let conflict = original.is_const
            || (original.ty.is_some() && current_ty.is_some() && original.ty != current_ty);
        if conflict {
            conflict_ref(surface, binding.span.offset, conflict_body(&binding.name));
        }
    } else {
        slots.insert(
            binding.name.clone(),
            SlotInfo {
                ty: current_ty,
                is_const,
            },
        );
    }
}

/// Rest-parameter name collisions in one signature:
/// `(name, named parameter span, rest parameter span)` for
/// each rest parameter repeating an earlier parameter name
/// (named-vs-named repeats are lint warnings only, probed).
#[must_use]
pub(crate) fn rest_collisions(params: &[Param]) -> Vec<(String, Span, Span)> {
    let mut collisions = Vec::new();
    for (index, param) in params.iter().enumerate() {
        if param.rest
            && let Some(named) = params[..index]
                .iter()
                .find(|earlier| !earlier.rest && earlier.name == param.name)
        {
            collisions.push((param.name.clone(), named.span, param.span));
        }
    }
    collisions
}

/// Record and emit one ambiguous-reference use (signature
/// stage; rest collisions only, see module docs in `lint`
/// for the probed rules).
pub(crate) fn ambig_ref(surface: &mut Surface, name: &str, offset: usize) {
    *surface.rest_uses.entry(name.to_string()).or_insert(0) += 1;
    let mut reference = SurfaceRef::new(
        RefStage::Signature,
        Vec::new(),
        vec![(offset, format!("Ambiguous reference to {name}."))],
    );
    reference.unconditional = true;
    surface.refs.push(reference);
}

pub(crate) use crate::conflicttop::{
    top_class_def, top_function_def, top_interface_def, top_var_binding,
};
