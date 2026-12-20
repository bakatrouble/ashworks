// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pop resolution after exit-ifs and unpopped-push
//! promotion on the IR (step 4): ports of
//! Java `Graph.resolvePopsAfterExitIfs` (AVM2-gated)
//! and `promoteUnpoppedPushItemsToCommands` (first
//! run, pre-final-process position).
//!
//! Legacy pops carry a creation `order`, retained
//! on the IR pop forms at conversion and used for
//! matching exactly as upstream. Deviation: loop
//! condition/init/step expression lists are not
//! resolved (converted pushes there are value
//! expressions, not push statements).
//!
//! Assignment is exhaustive over the IR tree
//! (`resolve_pops_assign`), matching Java's direct
//! `resolvedValue` mutation by identity
//! (Graph.java:1650-1654). The former legacy Rust
//! `set_pop_resolved` walk only descended
//! Pop/If/Block/Binary/base-value and silently
//! dropped assignments for pops nested in other
//! command shapes (set-property targets, call
//! arguments), leaving `§§pop()` in sample output;
//! the IR resolves those per upstream.
//! `canMovePushedValues` side-effect checks use
//! `query::has_side_effect`, whose child-OR
//! default mirrors Java's base `hasSideEffect`
//! (GraphTargetItem.java:630); the legacy Rust
//! trait default was plain `false` (e.g. missing
//! GetProperty child-OR), so one further sample file
//! resolves-and-drops a push upstream keeps.
//!
//! Divergence record (ruling: accept IR=Java, do not
//! replicate legacy holes): sample files differing from
//! earlier captures, all IR=upstream — A1 assignment
//! identity (Graph.java:1650-1654; TemporaryItem
//! descent per `visitRecursively`): obj/Rope.as,
//! obj/Sweat.as, obj/InGameMenu.as,
//! obj/CustomElementLoader.as, obj/her/
//! HerPenisControl.as, obj/her/Tan.as. A2
//! child-OR side effects (GraphTargetItem.java:
//! 630-644; TemporaryItem delegation
//! TemporaryItem.java:131-133): obj/dialogue/
//! DialogueLibrary.as. Durable tests:
//! conditional_tails_test resolve cases.

use std::collections::HashSet;
use std::rc::Rc;

use super::cond_tails_check::is_block_stmt;
use super::final_process_as2::is_function_stmt;
use super::{ExprKind, ExprRef, Stmt};

pub(super) fn is_exit_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::ScriptEnd(_) | Stmt::Return(_) | Stmt::Throw(_))
        || matches!(stmt, Stmt::Text(text, _) if text.starts_with("§§invalid("))
        || matches!(
            stmt,
            Stmt::Expr(e) if matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "InvalidAvm2Item")
        )
}

pub(super) fn is_exit_if(stmt: &Stmt) -> bool {
    let Stmt::If {
        cond, then_, els, ..
    } = stmt
    else {
        return false;
    };
    if super::query::has_side_effect(cond) {
        return false;
    }
    let exit_branch: Option<&Vec<Stmt>> = if els.is_empty() {
        Some(then_)
    } else if then_.is_empty() {
        Some(els)
    } else {
        None
    };
    exit_branch.is_some_and(|branch| branch.last().is_some_and(is_exit_stmt))
}

fn is_set_temporary(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::TempAssign { .. } | Stmt::TempDecl { .. })
}

pub(super) fn temp_index_of_expr(
    expr: &ExprRef,
    out: &mut HashSet<i32>,
    seen: &mut HashSet<usize>,
) {
    let ptr = Rc::as_ptr(expr).cast::<()>() as usize;
    if !seen.insert(ptr) {
        return;
    }
    match &expr.kind {
        ExprKind::Temp { index, value, .. } => {
            out.insert(*index);
            if let Some(v) = value {
                temp_index_of_expr(v, out, seen);
            }
        }
        ExprKind::Local { .. } => {}
        _ => {
            for child in super::query::children(expr) {
                temp_index_of_expr(&child, out, seen);
            }
        }
    }
}

/// Side-effect freedom for a pushed value being moved
/// to a pop site: as `query::has_side_effect`, except
/// a temp READ whose temp is already set before the
/// push is a plain variable read (its `value` is the
/// definition already evaluated at the temp decl).
/// Unset temp reads keep the Java delegation
/// (`TemporaryItem.hasSideEffect` forwards to `value`).
pub(super) fn movable_se_free(
    expr: &super::ExprRef,
    temps_before: &HashSet<i32>,
    seen: &mut HashSet<usize>,
) -> bool {
    let ptr = Rc::as_ptr(expr).cast::<()>() as usize;
    if !seen.insert(ptr) {
        return true;
    }
    match &expr.kind {
        super::ExprKind::Temp {
            index, set: false, ..
        } if temps_before.contains(index) => true,
        super::ExprKind::As2Store { .. }
        | super::ExprKind::As2VarDecl { .. }
        | super::ExprKind::As2Function { .. }
        | super::ExprKind::As2Class { .. }
        | super::ExprKind::As2Interface { .. }
        | super::ExprKind::As2StrictMode { .. }
        | super::ExprKind::Call { .. }
        | super::ExprKind::CallMethod { .. }
        | super::ExprKind::New { .. }
        | super::ExprKind::SuperCall { .. }
        | super::ExprKind::SuperConstruct { .. }
        | super::ExprKind::Assign { .. }
        | super::ExprKind::AssignLocal { .. }
        | super::ExprKind::Delete { .. } => false,
        super::ExprKind::Lit(_)
        | super::ExprKind::Local { .. }
        | super::ExprKind::Global
        | super::ExprKind::GetLex { .. }
        | super::ExprKind::This { .. }
        | super::ExprKind::Slot { .. }
        | super::ExprKind::FunctionRef { .. }
        | super::ExprKind::Swap
        | super::ExprKind::Pop(_, _)
        | super::ExprKind::FindProperty { .. }
        | super::ExprKind::Default
        | super::ExprKind::Empty
        | super::ExprKind::Opaque { .. } => true,
        _ => super::query::children(expr)
            .iter()
            .all(|c| movable_se_free(c, temps_before, seen)),
    }
}

/// Whether pushed values can move to the pops (Java
/// `canMovePushedValues`).
fn can_move_pushed_values(list: &[Stmt], push_indices: &[usize], command_index: usize) -> bool {
    for &push_index in push_indices {
        let Some(Stmt::Push {
            value: Some(value), ..
        }) = list.get(push_index)
        else {
            return false;
        };
        let temps_before: HashSet<i32> = list[..push_index]
            .iter()
            .filter_map(|s| match s {
                Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } => Some(*index),
                _ => None,
            })
            .collect();
        if !movable_se_free(value, &temps_before, &mut HashSet::new()) {
            return false;
        }
        let mut read_temps: HashSet<i32> = HashSet::new();
        temp_index_of_expr(value, &mut read_temps, &mut HashSet::new());
        for between in &list[push_index + 1..command_index] {
            let between_temp = match between {
                Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } => Some(*index),
                _ => None,
            };
            if between_temp.is_some_and(|index| read_temps.contains(&index)) {
                return false;
            }
        }
    }
    true
}

/// Unresolved pop discovery in one expression
/// (legacy visit order; temp values descend, per
/// Java `visitRecursively`). `seen` memoizes every
/// node pointer: converted temp values form shared
/// DAGs (dup chains), so unmemoized descent is
/// exponential. Entries are `(expr pointer,
/// retained order)`.
pub(super) fn collect_pop_ptrs_expr(
    expr: &ExprRef,
    out: &mut Vec<(usize, i64)>,
    seen: &mut HashSet<usize>,
) {
    let ptr = Rc::as_ptr(expr).cast::<()>() as usize;
    if !seen.insert(ptr) {
        return;
    }
    match &expr.kind {
        ExprKind::Pop(None, order) => out.push((ptr, *order)),
        ExprKind::Local { .. } => {}
        _ => {
            for child in super::query::children(expr) {
                collect_pop_ptrs_expr(&child, out, seen);
            }
        }
    }
}

/// Unresolved pop ptrs of a statement in legacy
/// `getAllSubItemsRecursively` order (stmt itself
/// pop first, then direct exprs, then sublists).
fn collect_pop_ptrs_stmt(stmt: &Stmt, out: &mut Vec<(usize, i64)>, seen: &mut HashSet<usize>) {
    if matches!(stmt, Stmt::Pop(None, _)) {
        // Statement-level pops have no expr pointer;
        // use a synthetic per-stmt slot keyed by the
        // statement's own pointer in the list walk
        // (handled by the caller via stmt identity).
        return;
    }
    for e in stmt.direct_exprs() {
        collect_pop_ptrs_expr(&e, out, seen);
    }
    for sub in stmt.subs() {
        for s in sub {
            collect_pop_ptrs_stmt(s, out, seen);
        }
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "Java resolvePopsAfterExitIfs walk ported as written"
)]
pub fn resolve_pops_after_exit_ifs(list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        if is_block_stmt(&list[i]) || is_function_stmt(&list[i]) {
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
            i += 1;
            continue;
        }
        if matches!(list[i], Stmt::Push { .. }) {
            i += 1;
            continue;
        }
        // Collect unresolved pops (discovery order,
        // retained creation orders for matching).
        let stmt_pop_order = match &list[i] {
            Stmt::Pop(None, order) => Some(*order),
            _ => None,
        };
        let mut pop_ptrs: Vec<(usize, i64)> = Vec::new();
        let mut seen: HashSet<usize> = HashSet::new();
        collect_pop_ptrs_stmt(&list[i], &mut pop_ptrs, &mut seen);
        let mut orders: Vec<i64> = pop_ptrs.iter().map(|(_, order)| *order).collect();
        if let Some(order) = stmt_pop_order {
            orders.push(order);
        }
        orders.sort_unstable();
        orders.dedup();
        let pop_count = orders.len();
        if pop_count == 0 {
            i += 1;
            continue;
        }
        let mut push_indices: Vec<usize> = Vec::new();
        let mut start = i;
        while start > 0 {
            start -= 1;
            let prev = &list[start];
            if matches!(prev, Stmt::Push { .. }) {
                push_indices.insert(0, start);
                if push_indices.len() == pop_count {
                    break;
                }
            } else if !is_set_temporary(prev) && !is_exit_if(prev) {
                break;
            }
        }
        if push_indices.len() != pop_count || !can_move_pushed_values(list, &push_indices, i) {
            i += 1;
            continue;
        }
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
            for (ptr, pop_order) in &pop_ptrs {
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
        i += 1;
    }
}

/// Whether any unresolved pop exists in the tree
/// (Java `containsPopItems`). `seen` memoizes expr
/// pointers across the whole tree (shared temp
/// value DAGs; see `collect_pop_ptrs_expr`).
pub(super) fn contains_pop(stmts: &[Stmt], seen: &mut HashSet<usize>) -> bool {
    stmts.iter().any(|stmt| {
        matches!(stmt, Stmt::Pop(None, _))
            || stmt
                .direct_exprs()
                .iter()
                .any(|e| expr_contains_pop(e, seen))
            || stmt.subs().iter().any(|sub| contains_pop(sub, seen))
            || (matches!(stmt, Stmt::Expr(e) if matches!(&e.kind, ExprKind::As2Function { body, .. } if contains_pop(body, seen))))
    })
}

fn expr_contains_pop(expr: &ExprRef, seen: &mut HashSet<usize>) -> bool {
    let ptr = Rc::as_ptr(expr).cast::<()>() as usize;
    if !seen.insert(ptr) {
        return false;
    }
    matches!(expr.kind, ExprKind::Pop(None, _))
        || super::query::children(expr)
            .iter()
            .any(|c| expr_contains_pop(c, seen))
}

/// Java `promoteUnpoppedPushItemsToCommands`
/// (first run, pre-final-process position): marks
/// list-level pushes as comments when no unresolved
/// pops remain anywhere.
pub fn promote_unpopped_pushes(stmts: &mut Vec<Stmt>, shared_operand_stack: bool) {
    if shared_operand_stack || contains_pop(stmts, &mut HashSet::new()) {
        return;
    }
    mark_pushes(stmts);
}

fn mark_pushes(list: &mut Vec<Stmt>) {
    for stmt in list {
        if let Stmt::Push { as_comment, .. } = stmt {
            *as_comment = true;
        }
        for sub in stmt.subs_mut() {
            mark_pushes(sub);
        }
        if matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::As2Function { .. }))
            && let Stmt::Expr(e) = stmt
        {
            let expr_mut = Rc::make_mut(e);
            if let ExprKind::As2Function { body, .. } = &mut expr_mut.kind {
                mark_pushes(body);
            }
        }
    }
}
