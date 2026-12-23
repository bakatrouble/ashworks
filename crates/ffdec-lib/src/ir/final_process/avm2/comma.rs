// SPDX-License-Identifier: LGPL-3.0-or-later
//! Comma-sequence loop-header restructuring: legacy
//! `finalProcess` loop recognition can leave a comma
//! sequence in a loop condition/step (`do { } while (x,
//! y == z)`, `for (; c; a, b)`), which prints as an empty
//! body with the real body statements folded into the
//! header. Restructure in place with evaluation order
//! preserved:
//! - do-while: becomes `while (true) { body; prefixes;
//!   if (!last) break; }` (the reference shape for this
//!   graph form; pure prefix operands drop out);
//! - while / if: side-effect-free prefix operands are dead
//!   (their values are discarded) and drop out;
//! - for with a multi-item step: becomes `init; while (cond)
//!   { body-with-step-on-continue; step }` (continues bound
//!   to this loop run the step items first, as `for`
//!   semantics require).

use crate::ir::query::has_side_effect;
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt, UnOp};

fn expr_stmt(expr: ExprRef) -> Stmt {
    Stmt::Expr(expr)
}

/// Whether a comma-prefix item is a pure read whose value
/// is discarded: side-effect-free expressions and unset
/// temp reads (the temp was already computed at its set).
fn is_pure_prefix_item(item: &ExprRef) -> bool {
    !has_side_effect(item) || matches!(&item.kind, ExprKind::Temp { set: false, .. })
}

/// Flatten top-level comma items of a condition item list
/// into one operand sequence (`[Comma(a, b)]` and `[a, b]`
/// both become `[a, b]`).
fn flatten_comma(items: &[ExprRef]) -> Vec<ExprRef> {
    let mut out: Vec<ExprRef> = Vec::new();
    for item in items {
        match &item.kind {
            ExprKind::Comma(inner) => out.extend(inner.iter().cloned()),
            _ => out.push(item.clone()),
        }
    }
    out
}

/// Drop side-effect-free prefix items of a condition item
/// list (all but the last, whose value decides the branch).
fn drop_pure_prefix(cond: &mut Vec<ExprRef>) {
    let flat = flatten_comma(cond);
    if flat.len() > 1
        && flat[..flat.len() - 1].iter().all(is_pure_prefix_item)
        && let Some(final_item) = flat.last().cloned()
    {
        *cond = vec![final_item];
    }
}

/// Replace continues bound to `loop_id` in this list (and
/// nested statement lists) with step statements + continue.
fn retarget_continues(list: &mut Vec<Stmt>, loop_id: i64, step: &[ExprRef]) {
    let mut i = 0;
    while i < list.len() {
        if matches!(&list[i], Stmt::Continue { loop_id: id, .. } if *id == loop_id) {
            let cont = list[i].clone();
            let mut replacement: Vec<Stmt> = step.iter().cloned().map(expr_stmt).collect();
            replacement.push(cont);
            let tail: Vec<Stmt> = list.drain(i + 1..).collect();
            list.truncate(i);
            list.extend(replacement);
            i = list.len();
            list.extend(tail);
            continue;
        }
        for sub in list[i].subs_mut() {
            retarget_continues(sub, loop_id, step);
        }
        i += 1;
    }
}

/// Late pipeline sweep: comma-header lifting plus
/// negated-comparison simplification over the whole tree
/// (conditional-tail structuring runs after the
/// final-process walks and can form both shapes again).
pub fn lift_and_simplify_all(list: &mut Vec<Stmt>) {
    lift_comma_headers_all(list);
    crate::ir::final_process::avm2::invert::simplify_negated_comparisons(list);
}

/// Whole-tree sweep (late pipeline stages that can form
/// comma headers after the final-process walks): lift this
/// list, then recurse into nested statement lists.
pub fn lift_comma_headers_all(list: &mut Vec<Stmt>) {
    lift_comma_headers(list);
    for stmt in list.iter_mut() {
        for sub in stmt.subs_mut() {
            lift_comma_headers_all(sub);
        }
    }
}

/// Do-while comma condition at `index`: Java's graph
/// structuring emits `while (true) { body; prefixes; if
/// (!last) break; }` for this form (the assignment that
/// belongs in the body never reaches the header). Returns
/// whether it fired.
fn lift_do_while_at(list: &mut [Stmt], index: usize) -> bool {
    let flat = match &list[index] {
        Stmt::DoWhile { cond, .. } => flatten_comma(cond),
        _ => return false,
    };
    if flat.len() <= 1 {
        return false;
    }
    let Stmt::DoWhile {
        body,
        label,
        line,
        loop_id,
        ..
    } = &mut list[index]
    else {
        return false;
    };
    let id = *loop_id;
    let (final_item, prefix) = flat.split_last().unwrap_or_else(|| unreachable!("len > 1"));
    let mut new_body = std::mem::take(body);
    new_body.extend(
        prefix
            .iter()
            .filter(|item| !is_pure_prefix_item(item))
            .cloned()
            .map(expr_stmt),
    );
    new_body.push(Stmt::If {
        cond: Expr::new(ExprKind::Unary {
            op: UnOp::Not,
            operand: final_item.clone(),
            ty: None,
        }),
        then_: vec![Stmt::Break {
            label: None,
            script_end_return: false,
            loop_id: id,
        }],
        els: Vec::new(),
        decision_part: None,
        on_true_part: None,
        on_false_part: None,
    });
    list[index] = Stmt::While {
        cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
        body: new_body,
        label: *label,
        line: *line,
        loop_id: id,
    };
    true
}

/// For with a multi-item step at `index`: becomes
/// `init; while (cond) { body-with-step-on-continue; step }`.
/// Returns the next index to scan.
fn lift_for_at(list: &mut Vec<Stmt>, index: usize) -> Option<usize> {
    if !matches!(&list[index], Stmt::For { step, .. } if step.len() > 1) {
        return None;
    }
    let Stmt::For {
        init,
        cond,
        step,
        body,
        label,
        line,
        loop_id,
    } = &mut list[index]
    else {
        return None;
    };
    let init_items: Vec<Stmt> = init.iter().cloned().map(expr_stmt).collect();
    let cond_item = cond.clone();
    let step_items = step.clone();
    let id = *loop_id;
    let mut new_body = std::mem::take(body);
    retarget_continues(&mut new_body, id, &step_items);
    new_body.extend(step_items.iter().cloned().map(expr_stmt));
    let while_stmt = Stmt::While {
        cond: vec![cond_item],
        body: new_body,
        label: *label,
        line: *line,
        loop_id: id,
    };
    let tail: Vec<Stmt> = list.drain(index + 1..).collect();
    list.truncate(index);
    list.extend(init_items);
    list.push(while_stmt);
    let next = list.len();
    list.extend(tail);
    Some(next)
}

/// One list: restructure comma headers of its direct loop
/// statements (nested lists are handled by the walk).
pub fn lift_comma_headers(list: &mut Vec<Stmt>) {
    // NOTE: pure-read expression statements (`_loc4_;`) are
    // deliberately kept: later passes treat them as position
    // markers, and dropping them moved synthesized-body
    // expectations in `avm2_final_process_test`.
    let mut i = 0;
    while i < list.len() {
        if lift_do_while_at(list, i) {
            i += 1;
            continue;
        }
        if let Some(next) = lift_for_at(list, i) {
            i = next;
            continue;
        }
        match &mut list[i] {
            Stmt::While { cond, .. } => drop_pure_prefix(cond),
            Stmt::If { cond, .. } => {
                let pure_prefix = matches!(&cond.kind, ExprKind::Comma(items)
                    if items.len() > 1
                        && items[..items.len() - 1].iter().all(is_pure_prefix_item));
                if pure_prefix
                    && let ExprKind::Comma(mut items) = cond.kind.clone()
                    && let Some(final_item) = items.pop()
                {
                    *cond = final_item;
                }
            }
            _ => {}
        }
        i += 1;
    }
}
