// SPDX-License-Identifier: LGPL-3.0-or-later
//! Phase helpers of `resolve_pops_after_exit_ifs`
//! (split of `resolve_pops` for the layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use super::resolve_pops::{
    collect_pop_ptrs_stmt, is_exit_if, is_set_temporary, resolve_pops_after_exit_ifs,
};
use super::{ExprKind, ExprRef, Stmt};
use crate::ir::final_process::as2::is_function_stmt;
use crate::ir::final_process::cond_tails::check::is_block_stmt;

/// Recurses into block/function statements; `true` when handled.
pub(super) fn recurse_into_stmt(list: &mut [Stmt], i: usize) -> bool {
    if !(is_block_stmt(&list[i]) || is_function_stmt(&list[i])) {
        return false;
    }
    if is_function_stmt(&list[i]) {
        if let Stmt::Expr(e) = &mut list[i] {
            let expr_mut = Rc::make_mut(e);
            if let ExprKind::As2Function { body, .. } = &mut expr_mut.kind {
                resolve_pops_after_exit_ifs(body);
            }
        }
    } else {
        for sub in list[i].subs_mut() {
            resolve_pops_after_exit_ifs(sub);
        }
    }
    true
}

/// Unresolved pop orders of a statement (discovery
/// order, retained creation orders for matching).
pub(super) fn unresolved_pop_orders(stmt: &Stmt) -> (Vec<i64>, Vec<(usize, i64)>, Option<i64>) {
    // Collect unresolved pops (discovery order,
    // retained creation orders for matching).
    let stmt_pop_order = match stmt {
        Stmt::Pop(None, order) => Some(*order),
        _ => None,
    };
    let mut pop_ptrs: Vec<(usize, i64)> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    collect_pop_ptrs_stmt(stmt, &mut pop_ptrs, &mut seen);
    let mut orders: Vec<i64> = pop_ptrs.iter().map(|(_, order)| *order).collect();
    if let Some(order) = stmt_pop_order {
        orders.push(order);
    }
    orders.sort_unstable();
    orders.dedup();
    (orders, pop_ptrs, stmt_pop_order)
}

/// Push indices feeding `pop_count` pops before `i`.
pub(super) fn collect_push_indices(list: &[Stmt], i: usize, pop_count: usize) -> Vec<usize> {
    let mut push_indices: Vec<usize> = Vec::new();
    let mut start = i;
    // Set once the scan crossed a stack-neutral statement; the
    // pushes found beyond it must be position-independent values.
    let mut crossed = false;
    while start > 0 {
        start -= 1;
        let prev = &list[start];
        if let Stmt::Push { value, .. } = prev {
            if crossed && !value.as_ref().is_some_and(is_position_independent) {
                break;
            }
            push_indices.insert(0, start);
            if push_indices.len() == pop_count {
                break;
            }
        } else if !is_set_temporary(prev) && !is_exit_if(prev) {
            // Java stops here; a leftover push that no later
            // statement can change (a `findproperty` / activation
            // receiver spilled across an inline loop such as an E4X
            // filter) still reaches its pop, and leaving it
            // unresolved prints invalid `§§push`/`§§pop`.
            if !is_stack_neutral(prev) {
                break;
            }
            crossed = true;
        }
    }
    push_indices
}

/// A pushed value whose result does not depend on any statement
/// executed between the push and its pop.
fn is_position_independent(value: &ExprRef) -> bool {
    match &value.kind {
        ExprKind::FindProperty { .. } | ExprKind::Lit(_) | ExprKind::This { .. } => true,
        ExprKind::Opaque { name, .. } => name.as_ref() == "NewActivationAvm2Item",
        _ => false,
    }
}

/// A statement with no unresolved pop and no push of its own at
/// any depth: it leaves the operand stack as it found it.
fn is_stack_neutral(stmt: &Stmt) -> bool {
    if matches!(stmt, Stmt::Push { .. } | Stmt::Pop(..)) {
        return false;
    }
    let (orders, _, _) = unresolved_pop_orders(stmt);
    orders.is_empty()
        && stmt.subs().iter().all(|sub| {
            sub.iter()
                .all(|s| !matches!(s, Stmt::Push { .. }) && is_stack_neutral(s))
        })
}

/// Assignments by retained order (Java: sorted orders,
/// reversed push assignment).
pub(super) fn assign_pop_targets(
    list: &mut Vec<Stmt>,
    i: usize,
    orders: &[i64],
    push_indices: &[usize],
    pop_ptrs: &[(usize, i64)],
    stmt_pop_order: Option<i64>,
) {
    // Assignments by retained order (Java:
    // sorted orders, reversed push assignment).
    let mut targets: Vec<(usize, ExprRef)> = Vec::new();
    let mut stmt_value: Option<ExprRef> = None;
    for (p, order) in orders.iter().enumerate() {
        let push_index = push_indices[push_indices.len() - 1 - p];
        let Stmt::Push {
            value: Some(value), ..
        } = &list[push_index]
        else {
            continue;
        };
        for (ptr, pop_order) in pop_ptrs {
            if pop_order == order {
                targets.push((*ptr, value.clone()));
            }
        }
        if stmt_pop_order == Some(*order) {
            stmt_value = Some(value.clone());
        }
    }
    if let (Some(order), Some(value)) = (stmt_pop_order, stmt_value) {
        list[i] = Stmt::Pop(Some(value), order);
    }
    super::resolve_pops_assign::assign_pops_stmt(&mut list[i], &targets);
    for &push_index in push_indices.iter().rev() {
        list.remove(push_index);
    }
}
