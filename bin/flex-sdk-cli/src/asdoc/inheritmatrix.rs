//! Inherited-conflict matrix: found-member shapes and the
//! override/final/accessor-type checks applied to one
//! declaration (see `inheritconflict` module docs).

use crate::asdoc::inheritconflict::{Index, colon_form};
use crate::asdoc::memberdecl::{DeclAccess, DeclKind, MemberDecl};
use crate::asdoc::surface::{RefStage, Surface, SurfaceRef};

const INCOMPATIBLE_MSG: &str = "Incompatible override.";
const NOT_MARKED_MSG: &str = "Overriding a function that is not marked for override.";
const MUST_OVERRIDE_MSG: &str = "Method marked override must override another method.";
const FINAL_METHOD_MSG: &str = "Cannot redefine a final method.";
const FINAL_ACCESSOR_MSG: &str = "Cannot override a final accessor.";
const ACCESSOR_TYPES_MSG: &str = "Accessor types must match.";
const STATIC_OVERRIDE_MSG: &str = "Functions cannot be both static and override.";

/// Slot namespace of a found inherited member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FoundAccess {
    Public,
    Protected,
    Internal,
    Custom(String),
}

impl FoundAccess {
    pub(crate) fn label(&self) -> String {
        match self {
            FoundAccess::Public => "public".to_string(),
            FoundAccess::Protected => "protected".to_string(),
            FoundAccess::Internal => "internal".to_string(),
            FoundAccess::Custom(uri) => uri.clone(),
        }
    }

    pub(crate) fn level(&self) -> u8 {
        match self {
            FoundAccess::Public | FoundAccess::Custom(_) => 3,
            FoundAccess::Protected => 2,
            FoundAccess::Internal => 1,
        }
    }
}

#[derive(Clone)]
pub(crate) struct FoundKind {
    pub(crate) kind: DeclKind,
    pub(crate) is_final: bool,
    pub(crate) access: FoundAccess,
}

pub(crate) struct Found {
    /// Dotted name of the declaring type.
    pub(crate) owner: String,
    pub(crate) kinds: Vec<FoundKind>,
}

pub(crate) enum Lookup {
    Found(Found),
    /// Chain fully resolved to a root; nothing found.
    Complete,
    /// A base candidate could not be resolved; stay silent.
    Open,
}

fn push_ref(surface: &mut Surface, offset: usize, body: String) {
    let mut reference = SurfaceRef::new(RefStage::Conflict, Vec::new(), vec![(offset, body)]);
    reference.unconditional = true;
    surface.refs.push(reference);
}

fn access_inc(decl: &DeclAccess, found: &FoundAccess) -> bool {
    match (decl, found) {
        (DeclAccess::Custom(a), FoundAccess::Custom(b)) => a != b,
        (DeclAccess::Custom(_), _) | (_, FoundAccess::Custom(_)) => true,
        _ => decl.level() < found.level(),
    }
}

fn check_function_decl(surface: &mut Surface, decl: &MemberDecl, found: &Found) {
    let has = |kind: DeclKind| found.kinds.iter().any(|k| k.kind == kind);
    let slot_present = has(DeclKind::Var) || has(DeclKind::Const);
    let method_present = has(DeclKind::Method);
    let getter_present = has(DeclKind::Getter);
    let setter_declared = has(DeclKind::Setter);
    let final_method = found
        .kinds
        .iter()
        .any(|k| k.kind == DeclKind::Method && k.is_final);
    let final_accessor = found
        .kinds
        .iter()
        .any(|k| matches!(k.kind, DeclKind::Getter | DeclKind::Setter) && k.is_final);
    let primary = &found.kinds[0];
    let ns_inc = decl.owner_is_interface || access_inc(&decl.access, &primary.access);
    let inc = |surface: &mut Surface| push_ref(surface, decl.offset, INCOMPATIBLE_MSG.to_string());
    let not_marked = |surface: &mut Surface| {
        if !decl.is_override {
            push_ref(surface, decl.offset, NOT_MARKED_MSG.to_string());
        }
    };
    match decl.kind {
        DeclKind::Method => {
            if setter_declared && !getter_present && !method_present && !slot_present {
                // Setter-only slots are invisible to method
                // searches (probed clean / must-override).
                if decl.is_override {
                    push_ref(surface, decl.offset, MUST_OVERRIDE_MSG.to_string());
                }
                return;
            }
            if ns_inc {
                inc(surface);
            }
            if slot_present || getter_present {
                inc(surface);
            }
            if final_method {
                push_ref(surface, decl.offset, FINAL_METHOD_MSG.to_string());
            } else if final_accessor {
                push_ref(surface, decl.offset, FINAL_ACCESSOR_MSG.to_string());
            }
            not_marked(surface);
        }
        DeclKind::Getter => {
            if setter_declared && !getter_present && !method_present && !slot_present {
                return;
            }
            if ns_inc {
                inc(surface);
            }
            if method_present && !getter_present {
                inc(surface);
            }
            if final_accessor || final_method {
                push_ref(surface, decl.offset, FINAL_ACCESSOR_MSG.to_string());
            }
            not_marked(surface);
        }
        DeclKind::Setter => {
            if getter_present && !setter_declared && !method_present && !slot_present {
                return;
            }
            if method_present && !getter_present && !setter_declared && !slot_present {
                push_ref(surface, decl.offset, ACCESSOR_TYPES_MSG.to_string());
                return;
            }
            if ns_inc {
                inc(surface);
            }
            if final_accessor || final_method {
                push_ref(surface, decl.offset, FINAL_ACCESSOR_MSG.to_string());
            }
            not_marked(surface);
        }
        DeclKind::Var | DeclKind::Const => {}
    }
}

pub(crate) fn check_decl(index: &Index<'_>, surface: &mut Surface, decl: &MemberDecl) {
    if decl.is_static {
        if decl.is_override
            && matches!(
                decl.kind,
                DeclKind::Method | DeclKind::Getter | DeclKind::Setter
            )
        {
            push_ref(surface, decl.attrs_offset, STATIC_OVERRIDE_MSG.to_string());
            push_ref(surface, decl.offset, MUST_OVERRIDE_MSG.to_string());
        }
        return;
    }
    let Some(owner_def) = index.parsed_def(&decl.owner) else {
        return;
    };
    match index.lookup(decl, owner_def) {
        // Unresolved bases still report a dangling `override`
        // marker (probed: alongside the base-not-found header
        // error); found-based checks stay silent when open.
        Lookup::Open => {
            if decl.is_override
                && matches!(
                    decl.kind,
                    DeclKind::Method | DeclKind::Getter | DeclKind::Setter
                )
            {
                push_ref(surface, decl.offset, MUST_OVERRIDE_MSG.to_string());
            }
        }
        Lookup::Complete => {
            if decl.is_override
                && matches!(
                    decl.kind,
                    DeclKind::Method | DeclKind::Getter | DeclKind::Setter
                )
            {
                push_ref(surface, decl.offset, MUST_OVERRIDE_MSG.to_string());
            }
        }
        Lookup::Found(found) => match decl.kind {
            DeclKind::Var | DeclKind::Const => {
                let nsstr = if decl.owner_is_interface {
                    colon_form(&found.owner)
                } else {
                    let primary = &found.kinds[0];
                    let mut parts = vec![primary.access.label()];
                    parts.extend(index.interface_labels(&found.owner, &decl.name));
                    // Variable bindings (slots and accessors)
                    // re-list their slot namespace after any
                    // interface namespaces; method bindings do not.
                    let has_property = found
                        .kinds
                        .iter()
                        .any(|k| !matches!(k.kind, DeclKind::Method));
                    if has_property && parts.len() > 1 {
                        parts.push(primary.access.label());
                    }
                    parts.join(" ")
                };
                push_ref(
                    surface,
                    decl.offset,
                    format!(
                        "A conflict exists with inherited definition {}.{} in namespace {}.",
                        colon_form(&found.owner),
                        decl.name,
                        nsstr
                    ),
                );
            }
            DeclKind::Method | DeclKind::Getter | DeclKind::Setter => {
                check_function_decl(surface, decl, &found);
            }
        },
    }
}

/// Stable-sort each surface's Conflict-stage refs by
/// diagnostic offset (stage-time refs append after walk-time
/// refs; the reference reports in declaration order).
pub(crate) fn sort_conflict_refs(surface: &mut Surface) {
    let slots: Vec<usize> = surface
        .refs
        .iter()
        .enumerate()
        .filter(|(_, reference)| reference.stage == RefStage::Conflict)
        .map(|(index, _)| index)
        .collect();
    if slots.len() < 2 {
        return;
    }
    let mut taken: Vec<SurfaceRef> = slots
        .iter()
        .map(|&index| {
            std::mem::replace(
                &mut surface.refs[index],
                SurfaceRef::new(RefStage::Body, Vec::new(), Vec::new()),
            )
        })
        .collect();
    taken.sort_by_key(|reference| reference.diagnostics.first().map_or(0, |d| d.0));
    for (slot, reference) in slots.into_iter().zip(taken) {
        surface.refs[slot] = reference;
    }
}
