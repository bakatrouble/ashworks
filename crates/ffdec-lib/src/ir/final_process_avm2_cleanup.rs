// SPDX-License-Identifier: LGPL-3.0-or-later
//! Cleanup segments of `AVM2Graph.finalProcess` on the
//! IR (D3): level-0 self-assignment removal,
//! With/SetLocal cleanup with return/throw folding,
//! bottom-setlocal hoisting, and the after-hook
//! exception-set removal (legacy ports in
//! `avm2_graph/final_process_cleanup.rs`,
//! `final_process_bottom.rs`, `final_hooks.rs`).

use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;

use super::final_process_avm2::{Avm2FinalCtx, stmt_assign_value, strip_not_coerced};
use super::{ExprKind, ExprRef, Lit, Stmt};

/// (reg, value, addr) of a set-local stmt/expr form.
fn set_local_parts(stmt: &Stmt, ctx: &Avm2FinalCtx<'_>) -> Option<(i32, Option<ExprRef>, i32)> {
    match stmt {
        Stmt::AssignLocal { reg, value, .. } => Some((*reg, value.clone(), -1)),
        Stmt::Expr(e) => match &e.kind {
            ExprKind::AssignLocal { reg, value, .. } => {
                Some((*reg, value.clone(), ctx.expr_addr(e)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Strips duplicate-temp wrappers (Java
/// `getThroughDuplicate` for the slot-value read).
fn strip_temp_dup(expr: &ExprRef) -> ExprRef {
    let mut cur = expr.clone();
    loop {
        match &cur.kind {
            ExprKind::Temp {
                dup: true,
                value: Some(inner),
                ..
            } => cur = inner.clone(),
            _ => return cur,
        }
    }
}

/// Java `finalProcess` level-0 segment: removes
/// self-assignments through findproperty and activation
/// slots.
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn final_process_self_assignments(list: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    let constants = Avm2ConstantPool::new(ctx.abc.clone());
    let mut i = 0usize;
    while i < list.len() {
        let mut remove_current = false;
        let assign_parts = match &list[i] {
            Stmt::Assign { target, value, .. } => Some((target, value)),
            Stmt::Expr(e) => match &e.kind {
                ExprKind::Assign { target, value, .. } => Some((target, value)),
                _ => None,
            },
            _ => None,
        };
        if let Some((target, value)) = assign_parts {
            // SetProperty through findproperty.
            if let ExprKind::Member {
                base: Some(base),
                eval_name,
                display,
                ..
            } = &target.kind
                && matches!(base.kind, ExprKind::FindProperty { .. })
            {
                let prop_name = eval_name
                    .as_ref()
                    .map_or_else(|| display.to_string(), ToString::to_string);
                let value_reg = match value {
                    Some(v) => match &v.kind {
                        ExprKind::Local { reg, .. } => Some(*reg),
                        _ => None,
                    },
                    None => None,
                };
                if let Some(reg_index) = value_reg
                    && prop_name
                        == local_reg_name(
                            &ctx.data.avm2_local_reg_names,
                            reg_index,
                            &HashSet::new(),
                        )
                {
                    remove_current = true;
                }
            }
            // SetSlot through a new-activation object.
            if !remove_current
                && let ExprKind::Slot {
                    slot_object: Some(obj),
                    slot_name_index,
                    ..
                } = &target.kind
                && *slot_name_index >= 0
                && matches!(&obj.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "NewActivationAvm2Item")
            {
                let slot_value_reg = value.as_ref().and_then(|v| {
                    let stripped = strip_temp_dup(v);
                    match &stripped.kind {
                        ExprKind::Local { reg, .. } => Some(*reg),
                        _ => None,
                    }
                });
                if let Some(slot_reg) = slot_value_reg {
                    let slot_name = constants.multiname_get_name(
                        *slot_name_index,
                        &HashSet::new(),
                        &[],
                        true,
                        true,
                    );
                    if ctx
                        .data
                        .avm2_local_reg_names
                        .values()
                        .any(|name| name == &slot_name)
                    {
                        for (reg_index, name) in &ctx.data.avm2_local_reg_names {
                            if name == &slot_name && slot_reg == *reg_index {
                                remove_current = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
        if remove_current {
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

/// Java `finalProcess` With/SetLocal cleanup segment.
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn final_process_cleanup(list: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    let mut i = 0;
    while i < list.len() {
        // With scope replacement.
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

        // SetLocal folds.
        if let Some((reg_index, set_local_value, addr)) = set_local_parts(&list[i], ctx) {
            let set_local_ip = ctx.adr2pos(addr);
            let usages = ctx.usages_of(set_local_ip);
            let is_finally_exception = set_local_value.as_ref().is_some_and(|value| {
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
            });
            if is_finally_exception {
                list.remove(i);
                ctx.data.temporary_registers.insert(reg_index);
                continue;
            }
            if let Some(value) = set_local_value {
                let mut consumed = false;
                if i + 1 < list.len() && exit_local_reg(&list[i + 1]) == Some(reg_index) {
                    set_exit_value(&mut list[i + 1], value.clone());
                    list.remove(i);
                    consumed = true;
                }
                if consumed {
                    continue;
                }
                // Integer pushes before return/throw.
                let mut num_pushes = 0usize;
                while i + 1 + num_pushes < list.len() && is_integer_stmt(&list[i + 1 + num_pushes])
                {
                    num_pushes += 1;
                }
                if num_pushes > 0 {
                    if i + 1 + num_pushes < list.len() {
                        let target_index = i + 1 + num_pushes;
                        if exit_local_reg(&list[target_index]) == Some(reg_index) {
                            set_exit_value(&mut list[target_index], value.clone());
                            for _ in 0..num_pushes {
                                list.remove(i + 1);
                            }
                            list.remove(i);
                            continue;
                        }
                    } else if usages.is_empty() {
                        for _ in 0..num_pushes {
                            list.remove(i + 1);
                        }
                        list.remove(i);
                        continue;
                    }
                }
            }
        }

        // Integer pushes before continue/break/returnvoid.
        let is_exit_step = matches!(
            &list[i],
            Stmt::Continue { .. } | Stmt::Break { .. } | Stmt::Return(None)
        );
        if is_exit_step {
            let mut j = i;
            while j > 0 {
                j -= 1;
                if is_integer_stmt(&list[j]) {
                    list.remove(j);
                    i -= 1;
                } else {
                    break;
                }
            }
        }
        i += 1;
    }
}

/// Integer literal statement (Java
/// `IntegerValueAvm2Item` push form; the PushItem branch
/// is commented out upstream).
fn is_integer_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::Lit(Lit::Int(_, _, _))))
}

/// Local reg of a return/throw value (Java
/// `.value instanceof LocalRegAVM2Item`).
fn exit_local_reg(stmt: &Stmt) -> Option<i32> {
    let value = match stmt {
        Stmt::Return(Some(value)) | Stmt::Throw(value) => Some(value),
        _ => None,
    }?;
    match &value.kind {
        ExprKind::Local { reg, .. } => Some(*reg),
        _ => None,
    }
}

/// Sets a return/throw statement's value (Java
/// `base.value` assignment).
fn set_exit_value(stmt: &mut Stmt, value: ExprRef) {
    match stmt {
        Stmt::Return(slot) => *slot = Some(value),
        Stmt::Throw(slot) => *slot = value,
        _ => {}
    }
}

/// Java `finalProcessAfter` exception-set removal:
/// drop exception-valued set-slots, and exception-valued
/// set-locals with no remaining register usages.
pub fn final_process_exception_sets(list: &mut Vec<Stmt>, ctx: &mut Avm2FinalCtx<'_>) {
    let mut i = 0;
    while i < list.len() {
        let is_exception_set = stmt_assign_value(&list[i]).is_some_and(|v| {
            let stripped = strip_temp_dup(&v);
            matches!(stripped.kind, ExprKind::Exception { .. })
        });
        if is_exception_set {
            let is_set_slot = match &list[i] {
                Stmt::Assign { target, .. } => matches!(target.kind, ExprKind::Slot { .. }),
                Stmt::Expr(e) => match &e.kind {
                    ExprKind::Assign { target, .. } => {
                        matches!(target.kind, ExprKind::Slot { .. })
                    }
                    _ => false,
                },
                _ => false,
            };
            let is_set_local = set_local_parts(&list[i], ctx).is_some();
            let do_remove = if is_set_slot {
                true
            } else if is_set_local {
                let ip =
                    set_local_parts(&list[i], ctx).map_or(-1, |(_, _, addr)| ctx.adr2pos(addr));
                ctx.usages_of(ip).is_empty()
            } else {
                false
            };
            if do_remove {
                list.remove(i);
                continue;
            }
        }
        i += 1;
    }
}

/// Finally-exception setlocal removal over an
/// expression list (cond/init/step sublists; the rest
/// of the cleanup segment cannot fire on bare
/// expressions).
pub(super) fn cleanup_exprs_finally(list: &mut Vec<ExprRef>, ctx: &mut Avm2FinalCtx<'_>) {
    let mut i = 0;
    while i < list.len() {
        let is_finally = match &list[i].kind {
            ExprKind::AssignLocal { reg, value, .. } => {
                let is_exc = value.as_ref().is_some_and(|value| {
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
                });
                if is_exc {
                    ctx.data.temporary_registers.insert(*reg);
                }
                is_exc
            }
            _ => false,
        };
        if is_finally {
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

/// Exception-set removal over an expression list
/// (Java after-hook on cond/init/step sublists).
pub(super) fn exception_sets_exprs(list: &mut Vec<ExprRef>, ctx: &mut Avm2FinalCtx<'_>) {
    let mut i = 0;
    while i < list.len() {
        let (is_exception_set, is_set_slot, is_set_local, ip) = match &list[i].kind {
            ExprKind::AssignLocal { value, .. } => {
                let is_exc = value.as_ref().is_some_and(|v| {
                    let stripped = strip_temp_dup(v);
                    matches!(stripped.kind, ExprKind::Exception { .. })
                });
                (is_exc, false, true, ctx.adr2pos(ctx.expr_addr(&list[i])))
            }
            ExprKind::Assign { target, value, .. } => {
                let is_exc = value.as_ref().is_some_and(|v| {
                    let stripped = strip_temp_dup(v);
                    matches!(stripped.kind, ExprKind::Exception { .. })
                });
                let is_slot = matches!(target.kind, ExprKind::Slot { .. });
                (is_exc, is_slot, false, -1)
            }
            _ => (false, false, false, -1),
        };
        if is_exception_set && (is_set_slot || (is_set_local && ctx.usages_of(ip).is_empty())) {
            list.remove(i);
            continue;
        }
        i += 1;
    }
}
