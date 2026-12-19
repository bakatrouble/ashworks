// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch scrutinee temp fold of `AVM2Graph.finalProcess`
//! on the IR (FLEX-282 seam-2 port; split of
//! `final_process_avm2_switch` for the layout gate):
//! Java `checkSwitch` — a set-local whose only remaining
//! read is the following switch scrutinee folds into it.

use super::final_process_avm2::Avm2FinalCtx;
use super::{ExprKind, ExprRef, Stmt};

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
pub(super) fn fold_switch_scrutinee_temps(list: &mut Vec<Stmt>, ctx: &Avm2FinalCtx<'_>) {
    let _ = ctx;
    let mut i = 1usize;
    while i < list.len() {
        let fold = switch_scrutinee_fold(list, i);
        if let Some(value) = fold {
            list.remove(i - 1);
            if let Stmt::Switch { scrutinee, .. } = &mut list[i - 1] {
                *scrutinee = value;
            }
        }
        i += 1;
    }
}

/// The fold decision for the (prev, switch) pair at
/// `index`: returns the assigned value to fold in when
/// the scrutinee register is read nowhere else.
fn switch_scrutinee_fold(list: &[Stmt], index: usize) -> Option<ExprRef> {
    let scrutinee = match &list[index] {
        Stmt::Switch { scrutinee, .. } => scrutinee,
        _ => return None,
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
    // The scrutinee read itself is the only allowed read.
    if count_local_reads(list, reg) != 1 {
        return None;
    }
    Some(value)
}

/// Reads of local register `reg` in a statement tree.
fn count_local_reads(stmts: &[Stmt], reg: i32) -> usize {
    let mut count = 0usize;
    for stmt in stmts {
        for expr in stmt.direct_exprs() {
            count += count_local_reads_in_expr(&expr, reg);
        }
        for sub in stmt.subs() {
            count += count_local_reads(sub, reg);
        }
    }
    count
}

fn count_local_reads_in_expr(expr: &ExprRef, reg: i32) -> usize {
    let mut count = usize::from(matches!(&expr.kind, ExprKind::Local { reg: r, .. } if *r == reg));
    for child in super::query::children(expr) {
        count += count_local_reads_in_expr(&child, reg);
    }
    count
}
