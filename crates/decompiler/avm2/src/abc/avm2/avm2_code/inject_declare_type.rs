// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declared value type of one assignment in
//! `inject_declare_ir::handle_declare_reg_ir` (split
//! for the layout limit).

use ffdec_graph::ir::query;
use ffdec_graph::ir::{ExprKind, ExprRef, TypeExpr};

use super::inject_declare_ir::{DeclAssign, DeclaredRegisters, is_unknown_ty, return_ty};

/// Declared value type of one assignment in
/// `inject_declare_ir::handle_declare_reg_ir`.
pub(super) fn declare_value_type(
    assignment: &DeclAssign,
    declared_registers: &DeclaredRegisters,
    reg: i32,
    is_local_reg: bool,
    is_get_slot: bool,
    value: Option<&ExprRef>,
) -> Option<TypeExpr> {
    if matches!(assignment, DeclAssign::PostInc { .. }) {
        match assignment {
            DeclAssign::PostInc { expr } => {
                // Legacy inc/dec return type is the object's
                // type (param/local types from translate); the
                // IR operand carries none, so fall back to the
                // existing declaration instead of unbounded-ing
                // it (elision regression guard).
                let returned = return_ty(expr);
                if returned.is_some() {
                    returned
                } else {
                    declared_registers
                        .get(&reg)
                        .and_then(|decl| decl.ty.clone())
                }
            }
            _ => unreachable!(),
        }
    } else if let Some(v) = value
        && let ExprKind::Convert { ty, .. } | ExprKind::Coerce { ty, .. } = &v.kind
    {
        Some(ty.clone())
    } else if is_local_reg {
        match assignment {
            DeclAssign::LocalReg { ty, .. } => ty.clone(),
            _ => unreachable!(),
        }
    } else if is_get_slot {
        match assignment {
            DeclAssign::GetSlot { ty } => ty.clone(),
            _ => unreachable!(),
        }
    } else if let Some(value_item) = value {
        if query::is_simple(value_item)
            || matches!(value_item.kind, ExprKind::GetLex { .. })
            || matches!(value_item.kind, ExprKind::Local { .. })
        {
            return_ty(value_item)
        } else {
            let returned = return_ty(value_item);
            if is_unknown_ty(returned.as_ref()) {
                None
            } else {
                returned
            }
        }
    } else {
        None
    }
}
