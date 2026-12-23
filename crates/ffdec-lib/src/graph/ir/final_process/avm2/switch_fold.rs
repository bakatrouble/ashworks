// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch scrutinee temp fold of `AVM2Graph.finalProcess`
//! on the IR (seam-2 port; split of
//! `avm2/switch` for the layout limit):
//! Java `checkSwitch` — a set-local whose only remaining
//! read is the following switch scrutinee folds into it.

use std::collections::HashMap;

use crate::graph::ir::final_process::avm2::Avm2FinalCtx;
use crate::graph::ir::{ExprKind, ExprRef, Stmt};

/// Java `AVM2Graph.checkSwitch` on the IR (seam-2
/// port): when a switch scrutinee is a register read
/// and the immediately preceding statement assigns that
/// register with no other reads in the body tree, drop
/// the assignment and fold its value into the scrutinee.
/// Upstream keys on the set-local usage map by source
/// IP (comparisons removed from `other_sides`); at the
/// boundary the comparisons are already consumed by
/// switch formation, so remaining tree reads are the
/// exact remaining usages. Runs after pop resolution
/// substituted the scrutinee (the flipped print-time
/// hook saw only the unresolved Pop placeholder).
///
/// Read counts for the candidate registers are computed
/// once over the list and maintained incrementally: a
/// fold removes the single scrutinee read (the assigned
/// value's own reads leave and re-enter identically),
/// so only that register's count changes. Counting is
/// memoized per shared subtree (`Rc` identity) — operand
/// trees are DAGs under dup sharing, and re-walking
/// shared subtrees per path is exponential.
pub(super) fn fold_switch_scrutinee_temps(list: &mut Vec<Stmt>, ctx: &Avm2FinalCtx<'_>) {
    let _ = ctx;
    // Candidate registers: scrutinee locals with a
    // matching immediately-preceding assignment.
    let mut candidates: Vec<i32> = Vec::new();
    for index in 1..list.len() {
        if let Some((reg, _)) = switch_candidate(list, index)
            && !candidates.contains(&reg)
        {
            candidates.push(reg);
        }
    }
    if candidates.is_empty() {
        return;
    }
    let mut counts = count_candidate_reads(list, &candidates);
    let mut i = 1usize;
    while i < list.len() {
        if let Some((reg, value)) = switch_candidate(list, i)
            && counts.get(&reg) == Some(&1)
        {
            if let Some(count) = counts.get_mut(&reg) {
                *count -= 1;
            }
            list.remove(i - 1);
            if let Stmt::Switch { scrutinee, .. } = &mut list[i - 1] {
                *scrutinee = value;
            }
        }
        i += 1;
    }
}

/// The fold candidate for the (prev, switch) pair at
/// `index`: scrutinee register and assigned value.
fn switch_candidate(list: &[Stmt], index: usize) -> Option<(i32, ExprRef)> {
    let Stmt::Switch { scrutinee, .. } = &list[index] else {
        return None;
    };
    let ExprKind::Local { reg, .. } = &scrutinee.kind else {
        return None;
    };
    let reg = *reg;
    let value = match &list[index - 1] {
        Stmt::Expr(e) => match &e.kind {
            ExprKind::AssignLocal {
                reg: set_reg,
                value,
                compound_op: None,
                compound_value: None,
                ..
            } if *set_reg == reg => value.clone()?,
            _ => return None,
        },
        Stmt::AssignLocal {
            reg: set_reg,
            value,
            compound_op: None,
            compound_value: None,
            ..
        } if *set_reg == reg => value.clone()?,
        _ => return None,
    };
    Some((reg, value))
}

/// Exact read counts of `candidates` over the whole
/// statement list, memoized per shared subtree.
fn count_candidate_reads(list: &[Stmt], candidates: &[i32]) -> HashMap<i32, usize> {
    let mut memo: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut totals = vec![0usize; candidates.len()];
    walk_stmts(list, candidates, &mut memo, &mut totals);
    candidates
        .iter()
        .copied()
        .zip(totals)
        .filter(|(_, count)| *count > 0)
        .collect()
}

fn walk_stmts(
    stmts: &[Stmt],
    candidates: &[i32],
    memo: &mut HashMap<usize, Vec<usize>>,
    totals: &mut [usize],
) {
    for stmt in stmts {
        for expr in stmt.direct_exprs() {
            let counts = count_subtree(&expr, candidates, memo);
            for (total, count) in totals.iter_mut().zip(counts.iter()) {
                *total += *count;
            }
        }
        for sub in stmt.subs() {
            walk_stmts(sub, candidates, memo, totals);
        }
    }
}

/// Per-candidate-register read counts of one expression
/// subtree (iterative post-order; shared subtrees are
/// counted once and memoized by `Rc` identity).
fn count_subtree(
    root: &ExprRef,
    candidates: &[i32],
    memo: &mut HashMap<usize, Vec<usize>>,
) -> Vec<usize> {
    fn ptr_of(expr: &ExprRef) -> usize {
        std::rc::Rc::as_ptr(expr).cast::<()>() as usize
    }
    if let Some(counts) = memo.get(&ptr_of(root)) {
        return counts.clone();
    }
    let mut stack: Vec<(ExprRef, bool)> = vec![(root.clone(), false)];
    while let Some((expr, expanded)) = stack.pop() {
        let ptr = ptr_of(&expr);
        if memo.contains_key(&ptr) {
            continue;
        }
        if !expanded {
            stack.push((expr.clone(), true));
            for child in super::super::super::query::children(&expr) {
                if !memo.contains_key(&ptr_of(&child)) {
                    stack.push((child, false));
                }
            }
            continue;
        }
        let mut counts = vec![0usize; candidates.len()];
        if let ExprKind::Local { reg, .. } = &expr.kind
            && let Some(pos) = candidates.iter().position(|candidate| candidate == reg)
        {
            counts[pos] += 1;
        }
        for child in super::super::super::query::children(&expr) {
            if let Some(child_counts) = memo.get(&ptr_of(&child)) {
                for (count, child_count) in counts.iter_mut().zip(child_counts.iter()) {
                    *count += *child_count;
                }
            }
        }
        memo.insert(ptr, counts);
    }
    memo.get(&ptr_of(root)).cloned().unwrap_or_default()
}
