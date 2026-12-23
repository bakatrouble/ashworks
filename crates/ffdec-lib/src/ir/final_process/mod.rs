// SPDX-License-Identifier: LGPL-3.0-or-later
//! Base `finalProcess` on the IR (D3): port of
//! Java `Graph.finalProcess` base segment (legacy port
//! in `graph::finalize::final_process`): constant-true-if
//! flattening and line-based for-loop recognition.
//! The AVM2 dialect segments and `finalProcessAfter`
//! follow in later slices; the per-list recursion here
//! mirrors `finalProcessAll` minus the after hook.

pub(crate) mod after;
pub(crate) mod as2;
pub mod avm2;
pub(crate) mod breaks;
pub mod cleanup_parts;
pub mod cond_tails;
pub mod process_if_gotos;
pub mod process_if_gotos_phase2;

use crate::ir::final_process::cond_tails::check::is_block_stmt;
use crate::ir::{Dialect, Expr, ExprKind, ExprRef, Lit, Stmt};

/// Base `finalProcessAll` walk (Java `finalProcessAll`):
/// per list, base final process, recurse into block
/// subs, then base final-process-after.
pub fn base_final_process_all(stmts: &mut Vec<Stmt>, _dialect: Dialect) {
    walk(stmts, 0);
}

fn walk(list: &mut Vec<Stmt>, level: i32) {
    base_final_process(list);
    crate::ir::final_process::avm2::comma::lift_comma_headers(list);
    crate::ir::final_process::avm2::invert::simplify_negated_comparisons(list);
    let mut block_indices: Vec<usize> = Vec::new();
    for (i, item) in list.iter().enumerate() {
        if is_block_stmt(item) {
            block_indices.push(i);
        }
    }
    for idx in block_indices {
        let mut subs = list[idx].subs_mut();
        for sub in &mut subs {
            walk(sub, level + 1);
        }
    }
    crate::ir::final_process::after::base_final_process_after(list, level);
}

/// Source line of a statement (Java `getLine()`):
/// loop statements retain theirs; expression-carrying
/// statements use their expression's line.
#[must_use]
pub fn stmt_line(stmt: &Stmt) -> i32 {
    match stmt {
        Stmt::While { line, .. }
        | Stmt::UniversalLoop { line, .. }
        | Stmt::DoWhile { line, .. }
        | Stmt::For { line, .. } => *line,
        Stmt::Expr(e) => e.line,
        Stmt::AssignLocal { value, .. } => value.as_ref().map_or(0, |v| v.line),
        Stmt::Assign { target, .. } => target.line,
        Stmt::TempDecl { value, .. } | Stmt::Throw(value) => value.line,
        Stmt::TempAssign { value, .. } => value.as_ref().map_or(0, |v| v.line),
        Stmt::If { cond, .. } => cond.line,
        Stmt::Return(value) => value.as_ref().map_or(0, |v| v.line),
        Stmt::Pop(value, _) => value.as_ref().map_or(0, |v| v.line),
        Stmt::Push { value, .. } => value.as_ref().map_or(0, |v| v.line),
        _ => 0,
    }
}

/// Whether the statement is a loop item (Java
/// `instanceof LoopItem` via `as_loop_item`).
#[must_use]
pub fn is_loop_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::While { .. }
            | Stmt::UniversalLoop { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::ForIn { .. }
    )
}

/// Loop id retained on a loop statement, when present.
#[must_use]
pub fn loop_stmt_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::While { loop_id, .. }
        | Stmt::UniversalLoop { loop_id, .. }
        | Stmt::DoWhile { loop_id, .. }
        | Stmt::For { loop_id, .. }
        | Stmt::ForIn { loop_id, .. }
        | Stmt::Switch { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

/// Converts a statement to a for-init/step expression
/// (legacy first/final commands are items; IR for lists
/// hold expressions). Non-expression statements return
/// `None` and abort that conversion.
fn stmt_to_expr(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => Some(e.clone()),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
        } => Some(Expr::at(
            ExprKind::AssignLocal {
                reg: *reg,
                value: value.clone(),
                compound_op: compound_op.clone(),
                compound_value: compound_value.clone(),
                ty: ty.clone(),
                hide_value: *hide_value,
                declared_ty: declared.then(|| ty.clone()).unwrap_or_default(),
            },
            stmt_line(stmt),
        )),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
            declared,
        } => Some(Expr::at(
            ExprKind::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: compound.clone(),
                ty: ty.clone(),
                declared_ty: declared.then(|| ty.clone()).unwrap_or_default(),
                init_property: false,
            },
            stmt_line(stmt),
        )),
        Stmt::TempAssign { index, value } => Some(Expr::at(
            ExprKind::Temp {
                index: *index,
                value: value.clone(),
                dup_src: false,
                dup: false,
                set: true,
                declaration: false,
            },
            stmt_line(stmt),
        )),
        Stmt::TempDecl { index, value, .. } => Some(Expr::at(
            ExprKind::Temp {
                index: *index,
                value: Some(value.clone()),
                dup_src: false,
                dup: false,
                set: true,
                declaration: false,
            },
            stmt_line(stmt),
        )),
        Stmt::Pop(value, order) => Some(Expr::at(
            ExprKind::Pop(value.clone(), *order),
            stmt_line(stmt),
        )),
        _ => None,
    }
}

/// Base `finalProcess` of one list.
pub fn base_final_process(list: &mut Vec<Stmt>) {
    flatten_true_ifs(list);
    let mut to_delete = vec![false; list.len()];
    for i in 0..list.len() {
        if for_init_fold(list, i, &mut to_delete) {
            continue;
        }
        if !matches!(list[i], Stmt::While { .. }) {
            continue;
        }
        let while_expr_line = stmt_line(&list[i]);
        if while_expr_line == 0 {
            continue;
        }
        let for_first = while_preceding_items(list, i, while_expr_line, &mut to_delete);
        let for_final = while_trailing_items(list, i, while_expr_line);
        if for_first.is_empty() && for_final.is_empty() {
            continue;
        }
        convert_while_to_for(
            list,
            i,
            while_expr_line,
            &for_first,
            for_final,
            &mut to_delete,
        );
    }
    delete_marked(list, &to_delete);
}

/// Flattens constant-true branches (Java comment).
fn flatten_true_ifs(list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        let is_true_if = matches!(
            &list[i],
            Stmt::If { cond, .. }
                if matches!(cond.kind, ExprKind::Lit(Lit::Bool(true)))
        );
        if is_true_if {
            let removed = list.remove(i);
            let Stmt::If { then_, .. } = removed else {
                unreachable!("checked above");
            };
            let count = then_.len();
            for (offset, item) in then_.into_iter().enumerate() {
                list.insert(i + offset, item);
            }
            if count == 0 {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
}

/// Folds a preceding same-line stmt into a for-init;
/// `true` when the statement is a for.
fn for_init_fold(list: &mut [Stmt], i: usize, to_delete: &mut [bool]) -> bool {
    if matches!(list[i], Stmt::For { .. }) {
        let expr_line = stmt_line(&list[i]);
        if expr_line > 0 && i > 0 {
            let prev_line = stmt_line(&list[i - 1]);
            let prev_is_loop = is_loop_stmt(&list[i - 1]);
            if prev_line == expr_line
                && !prev_is_loop
                && let Some(prev_expr) = stmt_to_expr(&list[i - 1])
            {
                to_delete[i - 1] = true;
                if let Stmt::For { init, .. } = &mut list[i] {
                    init.insert(0, prev_expr);
                }
            }
        }
        return true;
    }
    false
}

/// Preceding same-line items before a while.
fn while_preceding_items(
    list: &[Stmt],
    i: usize,
    while_expr_line: i32,
    to_delete: &mut [bool],
) -> Vec<Stmt> {
    let mut for_first: Vec<Stmt> = Vec::new();
    let mut j = i;
    while j > 0 {
        let prev = &list[j - 1];
        if stmt_line(prev) == while_expr_line && !is_loop_stmt(prev) {
            for_first.push(prev.clone());
            to_delete[j - 1] = true;
            j -= 1;
        } else {
            break;
        }
    }
    for_first.reverse();
    for_first
}

/// Trailing same-line while commands (taken from the body).
fn while_trailing_items(list: &mut [Stmt], i: usize, while_expr_line: i32) -> Vec<Stmt> {
    let mut for_final: Vec<Stmt> = Vec::new();
    {
        let Stmt::While { body, .. } = &mut list[i] else {
            unreachable!("checked above");
        };
        let mut k = body.len();
        while k > 0 {
            let idx = k - 1;
            if stmt_line(&body[idx]) == while_expr_line && !is_loop_stmt(&body[idx]) {
                let taken = body.remove(idx);
                for_final.insert(0, taken);
                k -= 1;
            } else {
                break;
            }
        }
    }
    for_final
}

/// Converts a while to for, or puts everything back.
fn convert_while_to_for(
    list: &mut [Stmt],
    i: usize,
    while_expr_line: i32,
    for_first: &[Stmt],
    for_final: Vec<Stmt>,
    to_delete: &mut [bool],
) {
    // Expression extraction for the for lists; on any
    // non-expression item, put everything back (Java
    // put-back path) and keep the while.
    let first_exprs: Option<Vec<ExprRef>> = for_first.iter().map(stmt_to_expr).collect();
    let final_exprs: Option<Vec<ExprRef>> = for_final.iter().map(stmt_to_expr).collect();
    let (Some(first_exprs), Some(final_exprs)) = (first_exprs, final_exprs) else {
        for (offset, _) in for_first.iter().enumerate() {
            if i > offset {
                to_delete[i - 1 - offset] = false;
            }
        }
        if let Stmt::While { body, .. } = &mut list[i] {
            body.extend(for_final);
        }
        return;
    };
    if for_first.len() > 1 || for_final.len() > 1 {
        // Put back (Java).
        for (offset, _) in for_first.iter().enumerate() {
            if i > offset {
                to_delete[i - 1 - offset] = false;
            }
        }
        if let Stmt::While { body, .. } = &mut list[i] {
            body.extend(for_final);
        }
    } else {
        let (whi_empty, label, loop_id) = {
            let Stmt::While {
                body,
                label,
                loop_id,
                ..
            } = &list[i]
            else {
                unreachable!("checked above");
            };
            (body.is_empty(), *label, *loop_id)
        };
        if whi_empty && for_first.is_empty() {
            if let Stmt::While { body, .. } = &mut list[i] {
                body.extend(for_final);
            }
        } else {
            // Convert while -> for.
            let Stmt::While { cond, body, .. } = &mut list[i] else {
                unreachable!("checked above");
            };
            let last_expr = cond
                .pop()
                .unwrap_or_else(|| Expr::new(ExprKind::Lit(Lit::Bool(true))));
            let mut first_commands = first_exprs;
            first_commands.extend(cond.iter().cloned());
            let taken_body = std::mem::take(body);
            list[i] = Stmt::For {
                init: first_commands,
                cond: last_expr,
                step: final_exprs,
                body: taken_body,
                label,
                line: while_expr_line,
                loop_id,
            };
        }
    }
}

/// Deletes marked items.
fn delete_marked(list: &mut Vec<Stmt>, to_delete: &[bool]) {
    let mut idx = to_delete.len();
    while idx > 0 {
        idx -= 1;
        if to_delete[idx] && idx < list.len() {
            list.remove(idx);
        }
    }
}
