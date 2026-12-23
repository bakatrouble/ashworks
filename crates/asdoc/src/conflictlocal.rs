//! Function-local definition-conflict checks (see `conflict`
//! module docs for the probed rules).

use std::cell::RefCell;
use std::collections::HashMap;

use ash_asc_parser::ast::{Param, TypeRef, VarBinding};

use crate::conflict::{conflict_message, conflict_ref};
use crate::surface::Surface;

/// Function-scope original slot facts for definition-conflict
/// checks (`FlowAnalyzer.java:3425-3446`): concrete declared
/// type (parameters seed the map; catch parameters do not —
/// probed clean against same-name catch locals).
pub(crate) struct SlotInfo {
    pub ty: Option<String>,
    pub is_const: bool,
}

fn concrete_ty(ty: Option<&TypeRef>) -> Option<String> {
    ty.and_then(|ty| {
        if ty.is_star() {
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
        slots.entry(param.name.to_string()).or_insert(SlotInfo {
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
    if let Some(original) = slots.get(binding.name.as_str()) {
        let conflict = original.is_const
            || (original.ty.is_some() && current_ty.is_some() && original.ty != current_ty);
        if conflict {
            conflict_ref(
                surface,
                binding.span.offset,
                conflict_message(&binding.name),
            );
        }
    } else {
        slots.insert(
            binding.name.to_string(),
            SlotInfo {
                ty: current_ty,
                is_const,
            },
        );
    }
}
