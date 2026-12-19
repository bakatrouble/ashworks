// SPDX-License-Identifier: LGPL-3.0-or-later
//! Duplicated-comparison chain resolution of
//! `ActionGraph.finalProcess` on the IR (FLEX-282
//! AS2 boundary): a temp-cached comparison repeated
//! through nested if restores collapses the push/pop
//! scaffolding and rewrites restore temps to the
//! snapshot temp.
//!
//! Legacy forms: set-temporary statements are
//! `TempAssign`/`TempDecl`, cached temp reads are
//! `Temp { set: false }`, unresolved pops are
//! `Pop(None)`, comparisons are `Eq`/`Neq` binaries.

use std::collections::HashSet;
use std::rc::Rc;

use super::final_process_as2::is_enumerated_expr;
use super::{Expr, ExprKind, ExprRef, Stmt};

fn is_enumerate_expr(expr: &ExprRef) -> bool {
    matches!(&expr.kind,
        ExprKind::Call { callee, args, .. }
        if args.len() == 1
            && matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "§§enumerate"))
}

/// Cached temp read of `index` (Java
/// `isCachedTemporary`: temp-indexed read, not a
/// set-temporary).
fn is_cached_temporary(expr: &ExprRef, index: i32) -> bool {
    matches!(&expr.kind, ExprKind::Temp { index: i, set: false, .. } if *i == index)
}

fn is_invalid_expr(expr: &ExprRef, preserved_temp: i32, seen: &mut HashSet<usize>) -> bool {
    matches!(expr.kind, ExprKind::As2Function { .. })
        || matches!(expr.kind, ExprKind::Pop(None, _))
        || is_enumerate_expr(expr)
        || is_enumerated_expr(expr)
        || matches!(&expr.kind, ExprKind::Temp { index, set: true, .. } if *index == preserved_temp)
        || !seen.insert(Rc::as_ptr(expr).cast::<()>() as usize)
}

fn walk_expr(expr: &ExprRef, preserved_temp: i32, seen: &mut HashSet<usize>) -> bool {
    if is_invalid_expr(expr, preserved_temp, seen) {
        return false;
    }
    match &expr.kind {
        // Legacy temp/local reads do not descend
        // (TemporaryItem.visit is empty; LocalReg
        // visits only its (absent) base value).
        ExprKind::Local { .. } | ExprKind::Temp { set: false, .. } => true,
        ExprKind::Temp {
            set: true, value, ..
        } => value
            .as_ref()
            .is_none_or(|value| walk_expr(value, preserved_temp, seen)),
        _ => super::query::children(expr)
            .iter()
            .all(|child| walk_expr(child, preserved_temp, seen)),
    }
}

fn walk_stmt(stmt: &Stmt, preserved_temp: i32, seen: &mut HashSet<usize>) -> bool {
    let invalid = matches!(
        stmt,
        Stmt::Push { .. }
            | Stmt::Pop(None, _)
            | Stmt::Goto { .. }
            | Stmt::Label(_)
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
    ) || matches!(stmt, Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } if *index == preserved_temp);
    if invalid {
        return false;
    }
    for e in stmt.direct_exprs() {
        if !walk_expr(&e, preserved_temp, seen) {
            return false;
        }
    }
    for sub in stmt.subs() {
        for s in sub {
            if !walk_stmt(s, preserved_temp, seen) {
                return false;
            }
        }
    }
    true
}

fn leaves_preserved_stack_alone(commands: &[Stmt], preserved_temp: i32) -> bool {
    let mut seen: HashSet<usize> = HashSet::new();
    commands
        .iter()
        .all(|command| walk_stmt(command, preserved_temp, &mut seen))
}

fn comparison_sides(expr: &ExprRef) -> Option<(ExprRef, ExprRef)> {
    match &expr.kind {
        ExprKind::Binary {
            op: super::BinOp::Eq | super::BinOp::Neq,
            left,
            right,
            ..
        } => Some((left.clone(), right.clone())),
        _ => None,
    }
}

fn is_cached_comparison(if_stmt: &Stmt, temp: i32, preserved_temp: i32) -> bool {
    let Stmt::If { cond, .. } = if_stmt else {
        return false;
    };
    let Some((left, right)) = comparison_sides(cond) else {
        return false;
    };
    let other = if is_cached_temporary(&left, temp) {
        right
    } else if is_cached_temporary(&right, temp) {
        left
    } else {
        return false;
    };
    leaves_preserved_stack_alone(&[Stmt::Expr(other)], preserved_temp)
}

fn is_restored_comparison(commands: &[Stmt]) -> bool {
    commands.len() == 3
        && matches!(commands[0], Stmt::TempAssign { .. } | Stmt::TempDecl { .. })
        && matches!(commands[1], Stmt::Push { .. })
        && matches!(commands[2], Stmt::If { .. })
}

/// One restore level path (true = taken onTrue side).
#[derive(Clone, Copy)]
struct RestorePath {
    on_true: bool,
}

pub(super) fn resolve_duplicated_comparison_chains(list: &mut Vec<Stmt>) {
    let mut i = 1usize;
    while i + 2 < list.len() {
        if !resolve_chain_at(list, i) {
            i += 1;
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "Java resolveDuplicatedComparisonChains walk ported as written"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "Java chain walk ported as written"
)]
#[expect(
    unused_assignments,
    reason = "Java valid flag overwritten per branch before read"
)]
fn resolve_chain_at(list: &mut Vec<Stmt>, i: usize) -> bool {
    let snapshot_temp = match &list[i - 1] {
        Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } => *index,
        _ => return false,
    };
    if snapshot_temp <= 0 {
        return false;
    }
    let snapshot_value: Option<ExprRef> = match &list[i - 1] {
        Stmt::TempAssign { value, .. } => value.clone(),
        Stmt::TempDecl { value, .. } => Some(value.clone()),
        _ => None,
    };
    let Some(Stmt::Push {
        value: Some(push_value),
        ..
    }) = list.get(i)
    else {
        return false;
    };
    if !is_cached_temporary(push_value, snapshot_temp) {
        return false;
    }
    if !matches!(list[i + 1], Stmt::If { .. }) {
        return false;
    }
    if !matches!(list[i + 2], Stmt::Pop(None, _)) {
        return false;
    }
    let mut aliases: HashSet<i32> = HashSet::from([snapshot_temp]);
    let mut paths: Vec<RestorePath> = Vec::new();
    let mut current_temp = snapshot_temp;
    let mut valid = true;
    // Walk the chain through owned clones (read-only).
    let mut current_if: Option<Stmt> = Some(list[i + 1].clone());
    loop {
        let Some(current) = &current_if else {
            valid = false;
            break;
        };
        if !is_cached_comparison(current, current_temp, snapshot_temp) {
            valid = false;
            break;
        }
        let Stmt::If {
            then_: on_true,
            els: on_false,
            ..
        } = current
        else {
            unreachable!("checked above")
        };
        let restore_true = is_restored_comparison(on_true);
        let restore_false = is_restored_comparison(on_false);
        if restore_true == restore_false {
            valid = !restore_true
                && leaves_preserved_stack_alone(on_true, snapshot_temp)
                && leaves_preserved_stack_alone(on_false, snapshot_temp);
            break;
        }
        let on_true_side = restore_true;
        let unmatched: &[Stmt] = if on_true_side { on_true } else { on_false };
        let matched: &[Stmt] = if on_true_side { on_false } else { on_true };
        if !leaves_preserved_stack_alone(matched, snapshot_temp) {
            valid = false;
            break;
        }
        let restore_temp = match &unmatched[0] {
            Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } => *index,
            _ => {
                valid = false;
                break;
            }
        };
        let restore_value_is_unresolved_pop = temp_value(&unmatched[0])
            .is_some_and(|value| matches!(value.kind, ExprKind::Pop(None, _)));
        let unmatched_push_is_cached = match &unmatched[1] {
            Stmt::Push {
                value: Some(value), ..
            } => is_cached_temporary(value, restore_temp),
            _ => false,
        };
        if !restore_value_is_unresolved_pop
            || restore_temp <= 0
            || !aliases.insert(restore_temp)
            || !unmatched_push_is_cached
        {
            valid = false;
            break;
        }
        paths.push(RestorePath {
            on_true: on_true_side,
        });
        current_temp = restore_temp;
        current_if = match &unmatched[2] {
            stmt @ Stmt::If { .. } => Some(stmt.clone()),
            _ => None,
        };
    }
    if !valid || paths.is_empty() {
        return false;
    }
    let cached: ExprRef = Expr::new(ExprKind::Temp {
        index: snapshot_temp,
        value: Some(snapshot_value.unwrap_or_else(|| Expr::new(ExprKind::Pop(None, -1)))),
        dup_src: false,
        dup: false,
        set: false,
        declaration: false,
    });
    apply_restore_level(&mut list[i + 1], 0, &paths, &cached);
    list.remove(i + 2);
    list.remove(i);
    true
}

fn apply_restore_level(current: &mut Stmt, level: usize, paths: &[RestorePath], cached: &ExprRef) {
    let Some(path) = paths.get(level) else {
        return;
    };
    let Stmt::If { then_, els, .. } = current else {
        return;
    };
    let unmatched: &mut Vec<Stmt> = if path.on_true { then_ } else { els };
    let alias_temp = match &unmatched[0] {
        Stmt::TempAssign { index, .. } | Stmt::TempDecl { index, .. } => *index,
        _ => return,
    };
    // Resolve the restore pop to the snapshot temp.
    if let Some(value) = temp_value_mut(&mut unmatched[0]) {
        let value_mut = Rc::make_mut(value);
        if let ExprKind::Pop(resolved, _) = &mut value_mut.kind {
            *resolved = Some(cached.clone());
        }
    }
    if let Stmt::If { cond, .. } = &mut unmatched[2] {
        assign_cached_side(cond, alias_temp, cached);
    } else {
        return;
    }
    unmatched.remove(1);
    if level + 1 < paths.len() {
        apply_restore_level(&mut unmatched[1], level + 1, paths, cached);
    }
}

/// Set-temporary value expr of a stmt (Java
/// `SetTemporaryItem.value()`).
fn temp_value(stmt: &Stmt) -> Option<&ExprRef> {
    if let Stmt::TempAssign {
        value: Some(value), ..
    } = stmt
    {
        return Some(value);
    }
    if let Stmt::TempDecl { value, .. } = stmt {
        return Some(value);
    }
    None
}

/// Mutable set-temporary value slot of a stmt.
fn temp_value_mut(stmt: &mut Stmt) -> Option<&mut ExprRef> {
    if let Stmt::TempAssign {
        value: Some(value), ..
    } = stmt
    {
        return Some(value);
    }
    if let Stmt::TempDecl { value, .. } = stmt {
        return Some(value);
    }
    None
}

fn assign_cached_side(cond: &mut ExprRef, alias_temp: i32, cached: &ExprRef) {
    let cond_mut = Rc::make_mut(cond);
    if let ExprKind::Binary { left, right, .. } = &mut cond_mut.kind {
        if is_cached_temporary(left, alias_temp) {
            *left = cached.clone();
        } else {
            *right = cached.clone();
        }
    }
}
