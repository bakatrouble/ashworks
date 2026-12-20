// SPDX-License-Identifier: LGPL-3.0-or-later
//! Cross-list pop resolution fallback: unresolved
//! pops whose matching pushes sit in an enclosing
//! statement list (branch/clone stack joins lose the
//! operand stack across sublists; the per-list pass
//! in `resolve_pops` cannot see those pushes). A
//! document-order tree walk tracks preceding pushes
//! along the current path (branch-local pushes do not
//! leak out; barriers clear candidates, mirroring the
//! per-list backward walk), assigns them to direct
//! pops of each statement, then removes the consumed
//! push statements. Runs after the per-list pass, so
//! it only sees pops that pass left unresolved.

use std::collections::HashSet;

use super::resolve_pops::{collect_pop_ptrs_expr, movable_se_free, temp_index_of_expr};
use super::{ExprKind, ExprRef, Stmt};

#[derive(Clone)]
struct Cand {
    path: Vec<usize>,
    value: ExprRef,
    temps_before: HashSet<i32>,
    seq: usize,
}

#[derive(Default)]
struct WalkState {
    seq: usize,
    temp_sets: Vec<(usize, i32)>,
}

/// Direct (non-sublist) unresolved pops of a statement:
/// `(expr pointer, order)` pairs plus a statement-level
/// pop order for `Stmt::Pop` forms.
fn direct_pops(stmt: &Stmt) -> (Vec<(usize, i64)>, Option<i64>) {
    let stmt_order = match stmt {
        Stmt::Pop(None, order) => Some(*order),
        _ => None,
    };
    let mut out: Vec<(usize, i64)> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for e in stmt.direct_exprs() {
        collect_pop_ptrs_expr(&e, &mut out, &mut seen);
    }
    (out, stmt_order)
}

fn is_barrier(stmt: &Stmt) -> bool {
    // An `If` does not clear candidates: dup'd values
    // consumed inside a branch are still the stack-join
    // values after it, and only unresolved (underflowed)
    // pops ever consume candidates here.
    !matches!(
        stmt,
        Stmt::Push { .. } | Stmt::TempDecl { .. } | Stmt::TempAssign { .. } | Stmt::If { .. }
    ) && !super::resolve_pops::is_exit_if(stmt)
}

fn walk(
    list: &[Stmt],
    path: &mut Vec<usize>,
    cands: &mut Vec<Cand>,
    assigns: &mut Vec<(usize, ExprRef)>,
    order_assigns: &mut Vec<(i64, ExprRef)>,
    removals: &mut Vec<Vec<usize>>,
    st: &mut WalkState,
) {
    let snapshot: Vec<Cand> = cands.clone();
    for (i, stmt) in list.iter().enumerate() {
        path.push(i);
        let (ptrs, stmt_order) = direct_pops(stmt);
        let mut orders: Vec<i64> = ptrs.iter().map(|(_, o)| *o).collect();
        if let Some(o) = stmt_order {
            orders.push(o);
        }
        orders.sort_unstable();
        orders.dedup();
        if !orders.is_empty() && cands.len() >= orders.len() {
            let used: Vec<&Cand> = cands[cands.len() - orders.len()..].iter().collect();
            let movable = used.iter().all(|cand| {
                movable_se_free(&cand.value, &cand.temps_before, &mut HashSet::new())
                    && cand.value_has_no_conflict(st)
            });
            if movable {
                for (p, order) in orders.iter().enumerate() {
                    let cand = used[used.len() - 1 - p];
                    for (ptr, pop_order) in &ptrs {
                        if pop_order == order {
                            assigns.push((*ptr, cand.value.clone()));
                        }
                    }
                    if stmt_order == Some(*order) {
                        order_assigns.push((*order, cand.value.clone()));
                    }
                }
                for cand in &used {
                    removals.push(cand.path.clone());
                }
            }
        }
        // Recurse with branch-local candidate restore.
        let sub_snapshot: Vec<Cand> = cands.clone();
        for (si, sub) in stmt.subs().iter().enumerate() {
            path.push(si);
            walk(sub, path, cands, assigns, order_assigns, removals, st);
            path.pop();
        }
        *cands = sub_snapshot;
        match stmt {
            Stmt::Push {
                value: Some(value), ..
            } => {
                let temps_before: HashSet<i32> = st.temp_sets.iter().map(|(_, t)| *t).collect();
                cands.push(Cand {
                    path: path.clone(),
                    value: value.clone(),
                    temps_before,
                    seq: st.seq,
                });
            }
            Stmt::TempDecl { index, .. } | Stmt::TempAssign { index, .. } => {
                st.temp_sets.push((st.seq, *index));
            }
            _ if is_barrier(stmt) => {
                cands.clear();
            }
            _ => {}
        }
        st.seq += 1;
        path.pop();
    }
    *cands = snapshot;
}

trait CandConflict {
    fn value_has_no_conflict(&self, st: &WalkState) -> bool;
}

impl CandConflict for Cand {
    fn value_has_no_conflict(&self, st: &WalkState) -> bool {
        let mut read_temps: HashSet<i32> = HashSet::new();
        temp_index_of_expr(&self.value, &mut read_temps, &mut HashSet::new());
        if read_temps.is_empty() {
            return true;
        }
        !st.temp_sets
            .iter()
            .any(|(seq, t)| *seq > self.seq && read_temps.contains(t))
    }
}

fn apply(list: &mut Vec<Stmt>, assigns: &[(usize, ExprRef)], order_assigns: &[(i64, ExprRef)]) {
    for stmt in list.iter_mut() {
        if let Stmt::Pop(None, order) = stmt
            && let Some((_, value)) = order_assigns.iter().find(|(o, _)| o == order)
        {
            *stmt = Stmt::Pop(Some(value.clone()), *order);
        }
        super::resolve_pops_assign::assign_pops_stmt(stmt, assigns);
        for sub in stmt.subs_mut() {
            apply(sub, assigns, order_assigns);
        }
    }
}

fn remove_at(list: &mut Vec<Stmt>, path: &[usize]) -> bool {
    if path.is_empty() {
        return false;
    }
    if path.len() == 1 {
        if path[0] < list.len() {
            list.remove(path[0]);
            return true;
        }
        return false;
    }
    let Some(stmt) = list.get_mut(path[0]) else {
        return false;
    };
    let mut subs: Vec<&mut Vec<Stmt>> = stmt.subs_mut();
    match subs.get_mut(path[1]) {
        Some(sub) => remove_at(sub, &path[1..]),
        None => false,
    }
}

/// Cross-list pop resolution (see module doc). Called
/// after the per-list pass; unresolved pops with no
/// preceding push on their path are left as-is.
pub fn resolve_pops_tree(list: &mut Vec<Stmt>) {
    let mut assigns: Vec<(usize, ExprRef)> = Vec::new();
    let mut order_assigns: Vec<(i64, ExprRef)> = Vec::new();
    let mut removals: Vec<Vec<usize>> = Vec::new();
    let mut st = WalkState::default();
    walk(
        list,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut assigns,
        &mut order_assigns,
        &mut removals,
        &mut st,
    );
    if assigns.is_empty() && order_assigns.is_empty() {
        return;
    }
    apply(list, &assigns, &order_assigns);
    removals.sort_by(|a, b| b.cmp(a));
    removals.dedup();
    for path in &removals {
        remove_at(list, path);
    }
}
