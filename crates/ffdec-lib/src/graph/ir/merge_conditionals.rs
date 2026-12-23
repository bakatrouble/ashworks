// SPDX-License-Identifier: LGPL-3.0-or-later
//! Duplicated-conditional merging on the IR
//! (step 5c): port of Java
//! `Graph.mergeDuplicatedConditionals`
//! (Graph.java:3354). Semantics follow the former
//! legacy Rust port (`graph/graph/
//! merge_conditionals.rs`): the read-temp recount
//! walks the current list plus the pre-merge root
//! snapshot with the matched pattern items
//! excluded (Java walks the live root).
//!
//! Java identity comparisons on
//! `getThroughDuplicate()` become structural
//! equality over the through-duplicate exprs
//! (temp nodes compare by index form, mirroring
//! the legacy type+temp-index clause).

use std::collections::HashSet;

use super::resolve_pops::contains_pop;
use super::temp_reads::{collect_temp_reads_list, collect_temp_reads_list_filtered};
use super::{ExprKind, ExprRef, Stmt, UnOp};
use crate::graph::ir::final_process::avm2::equal::expr_value_equals;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

/// Through-duplicate unwrap (Java
/// `getThroughDuplicate`): dup-family temp exprs
/// unwrap to their recorded value.
fn through_dup(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Temp {
            dup: true,
            value: Some(v),
            ..
        }
        | ExprKind::Temp {
            dup_src: true,
            value: Some(v),
            ..
        } => v.clone(),
        _ => expr.clone(),
    }
}

/// Java `getThroughDuplicate() ==` identity as
/// ported: value equality, or same temp form
/// (kind flags + index).
fn same_through_duplicate(a: &ExprRef, b: &ExprRef) -> bool {
    let ta = through_dup(a);
    let tb = through_dup(b);
    if expr_value_equals(&ta, &tb) {
        return true;
    }
    match (&ta.kind, &tb.kind) {
        (
            ExprKind::Temp {
                index: ia,
                dup: da,
                dup_src: sa,
                set: ea,
                ..
            },
            ExprKind::Temp {
                index: ib,
                dup: db,
                dup_src: sb,
                set: eb,
                ..
            },
        ) => ia == ib && da == db && sa == sb && ea == eb,
        _ => false,
    }
}

/// Unwraps `!` layers, returning the inner expr
/// and negation parity (Java `NotItem` walk).
fn unwrap_negated(mut condition: &ExprRef) -> (ExprRef, bool) {
    let mut negated = false;
    while let ExprKind::Unary {
        op: UnOp::Not,
        operand,
        ..
    } = &condition.kind
    {
        condition = operand;
        negated = !negated;
    }
    (condition.clone(), negated)
}

fn contains_push_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Push { .. })
        || stmt
            .subs()
            .iter()
            .any(|sub| sub.iter().any(contains_push_stmt))
}

/// Merges duplicated conditionals (Java
/// `mergeDuplicatedConditionals`). `root` is the
/// pre-merge snapshot of the top-level list.
pub fn merge_duplicated_conditionals(list: &mut Vec<Stmt>, root: &[Stmt]) {
    for stmt in list.iter_mut() {
        if is_block_stmt(stmt) {
            for sub in stmt.subs_mut() {
                merge_duplicated_conditionals(sub, root);
            }
        }
    }
    let mut i = 0;
    while i + 3 < list.len() {
        if !merge_one_conditional(list, root, i) {
            i += 1;
            continue;
        }
        if !matches!(
            list.get(i),
            Some(Stmt::TempAssign { .. } | Stmt::TempDecl { .. })
        ) {
            // Java: saved temp removed (i-- in Java).
            continue;
        }
        i += 1;
    }
}

/// One merge attempt at `list[i..i+3]`; returns
/// true when the pattern matched (Java continues
/// scanning at the same i after removals).
/// Pattern matched by [`merge_one_conditional`] at `i`.
struct MergePattern {
    saved_temp: i32,
    saved_value: ExprRef,
    first_cond: ExprRef,
    first_negated: bool,
}

/// Pattern-matching phase of [`merge_one_conditional`].
fn merge_pattern_at(list: &[Stmt], i: usize) -> Option<MergePattern> {
    // Saved temp declaration/assignment at i.
    let (saved_temp, saved_value) = match &list[i] {
        Stmt::TempAssign {
            index,
            value: Some(v),
        } => (*index, v.clone()),
        Stmt::TempDecl { index, value, .. } => (*index, value.clone()),
        _ => return None,
    };
    // Push of a duplicate-source temp at i+1.
    let pushed_expr = match &list[i + 1] {
        Stmt::Push {
            value: Some(value), ..
        } => value.clone(),
        _ => return None,
    };
    let pushed_temp = match &pushed_expr.kind {
        ExprKind::Temp {
            index,
            dup_src: true,
            ..
        } => *index,
        _ => return None,
    };
    // The two ifs at i+2 / i+3.
    let (first_cond, first_els_empty, first_then) = match &list[i + 2] {
        Stmt::If {
            cond, then_, els, ..
        } => (cond.clone(), els.is_empty(), then_.clone()),
        _ => return None,
    };
    let (second_cond, second_els_empty) = match &list[i + 3] {
        Stmt::If { cond, els, .. } => (cond.clone(), els.is_empty()),
        _ => return None,
    };
    let (first_condition, first_negated) = unwrap_negated(&first_cond);
    let (second_condition, second_negated) = unwrap_negated(&second_cond);
    let duplicate_temp = match &first_condition.kind {
        ExprKind::Temp {
            index,
            dup: true,
            dup_src: false,
            set: false,
            ..
        } => *index,
        _ => return None,
    };
    let second_is_unresolved_pop = matches!(second_condition.kind, ExprKind::Pop(None, _));
    if !second_is_unresolved_pop
        || first_negated == second_negated
        || !first_els_empty
        || !second_els_empty
        || contains_pop(&first_then, &mut HashSet::new())
    {
        return None;
    }
    if saved_temp != pushed_temp
        || saved_temp != duplicate_temp
        || !same_through_duplicate(&saved_value, &pushed_expr)
        || !same_through_duplicate(&saved_value, &first_condition)
    {
        return None;
    }
    if first_then.iter().any(contains_push_stmt) {
        return None;
    }
    Some(MergePattern {
        saved_temp,
        saved_value,
        first_cond,
        first_negated,
    })
}

fn merge_one_conditional(list: &mut Vec<Stmt>, root: &[Stmt], i: usize) -> bool {
    let Some(pattern) = merge_pattern_at(list, i) else {
        return false;
    };
    let MergePattern {
        saved_temp,
        saved_value,
        first_cond,
        first_negated,
    } = pattern;

    let original_condition = first_cond;
    let new_expression = if first_negated {
        super::query::invert(&saved_value)
    } else {
        saved_value.clone()
    };
    let merged_on_false = match &mut list[i + 3] {
        Stmt::If { then_, .. } => std::mem::take(then_),
        _ => return false,
    };
    match &mut list[i + 2] {
        Stmt::If { cond, els, .. } => {
            *cond = new_expression;
            *els = merged_on_false;
        }
        _ => return false,
    }
    list.remove(i + 3);
    list.remove(i + 1);

    // Read-temp recount: current list walks whole;
    // the pre-merge root snapshot skips the matched
    // pattern temp items (their reads no longer
    // exist after the removals above).
    let mut read_temps = collect_temp_reads_list(list);
    let skip = |candidate: &ExprRef| -> bool {
        let ExprKind::Temp {
            index,
            dup,
            dup_src,
            ..
        } = &candidate.kind
        else {
            return false;
        };
        (*dup || *dup_src)
            && *index == saved_temp
            && same_through_duplicate(candidate, &saved_value)
    };
    read_temps.extend(collect_temp_reads_list_filtered(root, &skip));
    if read_temps.contains(&saved_temp) {
        // Java restores by object identity (`first`);
        // after the removals above the merged if sits
        // at i+1. (The legacy Rust port re-read
        // list[i+2] here — a latent index bug.)
        match &mut list[i + 1] {
            Stmt::If { cond, .. } => *cond = original_condition,
            _ => return false,
        }
    } else {
        list.remove(i);
    }
    true
}
