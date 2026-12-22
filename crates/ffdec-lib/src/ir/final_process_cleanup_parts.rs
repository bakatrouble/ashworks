// SPDX-License-Identifier: LGPL-3.0-or-later
//! With-scope and finally-exception phases of
//! `final_process_avm2_cleanup::final_process_cleanup`
//! (split for the layout limit).

use super::final_process_avm2::{Avm2FinalCtx, strip_not_coerced};
use super::{ExprKind, ExprRef, Stmt};

/// With-scope rewrite phase of
/// `final_process_avm2_cleanup::final_process_cleanup`.
pub(super) fn cleanup_with_scope(list: &mut [Stmt], i: usize, ctx: &mut Avm2FinalCtx<'_>) {
    if matches!(&list[i], Stmt::With { .. })
        && let ExprKind::AssignLocal { value, .. } = &match &list[i] {
            Stmt::With { target, .. } => target.kind.clone(),
            _ => unreachable!("checked above"),
        }
    {
        let target_addr = match &list[i] {
            Stmt::With { target, .. } => ctx.expr_addr(target),
            _ => unreachable!("checked above"),
        };
        let set_local_ip = ctx.adr2pos(target_addr);
        if ctx.usages_of(set_local_ip).is_empty()
            && let Some(scope_value) = value.clone()
        {
            // Matching WithEnd scopes have no IR form
            // (consumed at conversion); only the With
            // target is rewritten.
            if let Stmt::With { target, .. } = &mut list[i] {
                *target = scope_value;
            }
        }
    }
}

/// Whether a set-local value is the finally-exception
/// marker of
/// `final_process_avm2_cleanup::final_process_cleanup`.
pub(super) fn is_finally_exception_value(value: &ExprRef) -> bool {
    let stripped = strip_not_coerced(value);
    matches!(
        &stripped.kind,
        ExprKind::Exception {
            variable_name: 0,
            type_name: 0,
            catch_all: false,
            ..
        }
    )
}
