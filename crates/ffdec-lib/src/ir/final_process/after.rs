// SPDX-License-Identifier: LGPL-3.0-or-later
//! Base `finalProcessAfter` on the IR (D3):
//! port of Java `Graph.finalProcessAfter` base segment
//! (legacy port in `graph/graph/final_process.rs`):
//! exit-pop installation into a preceding block,
//! while-true/continue-outer restructuring, and the
//! level-0 redundant-break/trailing-continue cleanup
//! (`final_process_breaks`).

use std::collections::HashSet;

use crate::ir::final_process::breaks::{
    change_continue_to_break, eliminate_redundant_labeled_breaks, remove_trailing_continues,
};
use crate::ir::{ExprKind, Lit, Stmt};

/// Whether the statement is an exit item for the
/// after-process checks (legacy port `is_exit_item`:
/// AVM2 return/throw/script-end).
pub(super) fn is_exit_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Return(_) | Stmt::Throw(_) | Stmt::ScriptEnd(_))
}

/// Base `finalProcessAfter` of one list (Java
/// `Graph.finalProcessAfter` base segment).
pub fn base_final_process_after(list: &mut Vec<Stmt>, level: i32) {
    if list.len() >= 2 {
        let last_is_exit_pop = {
            let tail_item = &list[list.len() - 1];
            is_exit_stmt(tail_item)
                && match tail_item {
                    Stmt::Return(Some(value)) | Stmt::Throw(value) => {
                        matches!(value.kind, ExprKind::Pop(_, _))
                    }
                    _ => false,
                }
        };
        if last_is_exit_pop
            && crate::ir::final_process::cond_tails::check::is_block_stmt(&list[list.len() - 2])
        {
            let exit_item = list[list.len() - 1].clone();
            let block_index = list.len() - 2;
            if process_sub_blk(&mut list[block_index], &exit_item) {
                list.pop();
            }
        }
    }
    restructure_while_true_continue_outer(list);
    if level == 0 {
        eliminate_redundant_labeled_breaks(list, &HashSet::new(), None, &HashSet::new());
        remove_trailing_continues(list);
    }
}

/// Processes a block's subs for push replacement (Java
/// `processSubBlk`): when every sub ends in a push (or a
/// nested block that does), the replacement exit's value
/// is installed from the push; returns whether all subs
/// qualified and at least one push was seen.
fn process_sub_blk(block_item: &mut Stmt, replacement: &Stmt) -> bool {
    let mut all_sub_push = true;
    let mut at_least_one = false;
    for sub in block_item.subs_mut() {
        if sub.is_empty() {
            continue;
        }
        let mut last_pos = sub.len() - 1;
        let mut has_break = false;
        if matches!(sub[last_pos], Stmt::Break { .. }) && sub.len() >= 2 {
            has_break = true;
            last_pos -= 1;
        }
        if crate::ir::final_process::cond_tails::check::is_block_stmt(&sub[last_pos]) {
            if process_sub_blk(&mut sub[last_pos], replacement) {
                at_least_one = true;
            } else {
                all_sub_push = false;
            }
        } else if let Stmt::Push { value, .. } = &sub[last_pos] {
            let push_value = value.clone();
            sub[last_pos] = exit_with_value(replacement, push_value);
            if has_break {
                sub.pop();
            }
            at_least_one = true;
        } else if !is_exit_stmt(&sub[last_pos]) {
            all_sub_push = false;
        }
    }
    all_sub_push && at_least_one
}

/// Exit statement clone with its value replaced (Java
/// replacement item clone with `value` set from the push).
fn exit_with_value(replacement: &Stmt, value: Option<super::ExprRef>) -> Stmt {
    match replacement {
        Stmt::Return(_) => Stmt::Return(value),
        Stmt::Throw(_) => {
            Stmt::Throw(value.unwrap_or_else(|| crate::ir::Expr::new(ExprKind::Empty)))
        }
        other => other.clone(),
    }
}

/// Restructures an inner `while (true)` whose condition is
/// expressed by a continue of an outer loop (Java
/// `restructureWhileTrueContinueOuter`).
pub fn restructure_while_true_continue_outer(list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        let Some(plan) = while_restructure_plan(&list[i]) else {
            i += 1;
            continue;
        };
        let outer_loop_id = plan.outer_loop_id;
        let whi_loop_id = plan.whi_loop_id;
        if outer_loop_id == whi_loop_id {
            i += 1;
            continue;
        }
        // Trailing statements after the while (only on the
        // break path), minus trailing outer continues.
        let mut after: Vec<Stmt> = list[i + 1..].to_vec();
        while after.last().is_some_and(
            |last| matches!(last, Stmt::Continue { loop_id, .. } if *loop_id == outer_loop_id),
        ) {
            after.pop();
        }

        // Mutate the while body.
        let Stmt::While { body, .. } = &mut list[i] else {
            i += 1;
            continue;
        };
        if plan.outer_continuation.is_some() {
            *body = plan.body_from_if.clone().unwrap_or_default();
        } else {
            if !body.is_empty() {
                body.remove(0);
            }
            if let Some(body_from_if) = &plan.body_from_if {
                let cloned: Vec<Stmt> = body_from_if.clone();
                for (offset, item) in cloned.into_iter().enumerate() {
                    body.insert(offset, item);
                }
            }
        }
        change_continue_to_break(body, outer_loop_id, whi_loop_id);
        let break_count = count_breaks_of_loop(body, whi_loop_id);
        if !after.is_empty() {
            if break_count == 1 {
                insert_before_breaks_of_loop(body, whi_loop_id, &mut after, false);
            } else if break_count > 1 {
                insert_before_breaks_of_loop(body, whi_loop_id, &mut after, true);
            }
            // break_count == 0: unreachable after — dropped (Java).
        }

        // New condition from the if expression.
        let expr = if plan.invert_cond {
            crate::ir::query::invert(&plan.if_expression)
        } else {
            plan.if_expression.clone()
        };
        let Stmt::While { cond, .. } = &mut list[i] else {
            i += 1;
            continue;
        };
        *cond = vec![expr];

        list.truncate(i + 1);
        if let Some(outer_continuation) = &plan.outer_continuation {
            for item in outer_continuation.iter().cloned() {
                list.push(item);
            }
        }
        i += 1;
    }
}

/// Extracted restructure decision (Java locals).
struct WhileRestructurePlan {
    whi_loop_id: i64,
    outer_loop_id: i64,
    invert_cond: bool,
    body_from_if: Option<Vec<Stmt>>,
    outer_continuation: Option<Vec<Stmt>>,
    if_expression: super::ExprRef,
}

/// Extracts the restructure decision for a while item
/// (Java inline phase of `restructureWhileTrueContinueOuter`).
fn while_restructure_plan(item: &Stmt) -> Option<WhileRestructurePlan> {
    let Stmt::While {
        cond,
        body,
        loop_id: whi_loop_id,
        ..
    } = item
    else {
        return None;
    };
    let last_expr = cond.last()?;
    if !matches!(last_expr.kind, ExprKind::Lit(Lit::Bool(true))) {
        return None;
    }
    if body.is_empty() {
        return None;
    }
    let Stmt::If {
        cond: if_expression,
        then_: on_true,
        els: on_false,
        ..
    } = &body[0]
    else {
        return None;
    };
    let mut outer_loop_id: Option<i64> = None;
    let mut invert_cond = false;
    let mut body_from_if: Option<Vec<Stmt>> = None;
    let mut outer_continuation: Option<Vec<Stmt>> = None;

    let single_continue = |branch: &[Stmt]| {
        if branch.len() == 1 {
            match &branch[0] {
                Stmt::Continue { loop_id, .. } => Some(*loop_id),
                _ => None,
            }
        } else {
            None
        }
    };
    if on_false.is_empty()
        && let Some(id) = single_continue(on_true)
    {
        outer_loop_id = Some(id);
        invert_cond = true;
    } else if on_true.is_empty()
        && let Some(id) = single_continue(on_false)
    {
        outer_loop_id = Some(id);
    } else if let Some(id) = single_continue(on_true)
        && !on_false.is_empty()
    {
        outer_loop_id = Some(id);
        invert_cond = true;
        body_from_if = Some(on_false.clone());
    } else if let Some(id) = single_continue(on_false)
        && !on_true.is_empty()
    {
        outer_loop_id = Some(id);
        body_from_if = Some(on_true.clone());
    } else if body.len() > 1
        && let Stmt::Continue {
            loop_id: trailing, ..
        } = &body[body.len() - 1]
        && *trailing != *whi_loop_id
    {
        let trailing = *trailing;
        if on_false.is_empty() && !on_true.is_empty() {
            outer_loop_id = Some(trailing);
            body_from_if = Some(on_true.clone());
        } else if on_true.is_empty() && !on_false.is_empty() {
            outer_loop_id = Some(trailing);
            invert_cond = true;
            body_from_if = Some(on_false.clone());
        }
        if outer_loop_id.is_some() {
            outer_continuation = Some(body[1..body.len() - 1].to_vec());
        }
    }

    Some(WhileRestructurePlan {
        whi_loop_id: *whi_loop_id,
        outer_loop_id: outer_loop_id?,
        invert_cond,
        body_from_if,
        outer_continuation,
        if_expression: if_expression.clone(),
    })
}

/// Counts breaks targeting `loop_id` (Java
/// `countBreaksOfLoop`).
#[must_use]
pub fn count_breaks_of_loop(commands: &[Stmt], loop_id: i64) -> i32 {
    let mut count = 0;
    for item in commands {
        if matches!(item, Stmt::Break { loop_id: id, .. } if *id == loop_id) {
            count += 1;
        }
        for sub in item.subs() {
            count += count_breaks_of_loop(sub, loop_id);
        }
    }
    count
}

/// Inserts `to_insert` before each break of `loop_id`
/// (Java `insertBeforeBreaksOfLoop`).
pub fn insert_before_breaks_of_loop(
    commands: &mut Vec<Stmt>,
    loop_id: i64,
    to_insert: &mut Vec<Stmt>,
    clone_items: bool,
) {
    let inserted_code_exits = to_insert.last().is_some_and(is_exit_stmt);
    let mut i = 0;
    while i < commands.len() {
        let is_matching_break =
            matches!(&commands[i], Stmt::Break { loop_id: id, .. } if *id == loop_id);
        if is_matching_break {
            let insert_count = to_insert.len();
            if clone_items {
                let cloned: Vec<Stmt> = to_insert.clone();
                for (offset, item) in cloned.into_iter().enumerate() {
                    commands.insert(i + offset, item);
                }
            } else {
                let moving = std::mem::take(to_insert);
                for (offset, item) in moving.into_iter().enumerate() {
                    commands.insert(i + offset, item);
                }
            }
            if inserted_code_exits {
                let break_index = i + insert_count;
                if break_index < commands.len() {
                    commands.remove(break_index);
                }
                i += insert_count.saturating_sub(1);
            } else {
                i += insert_count;
            }
            if !clone_items {
                return;
            }
        } else if crate::ir::final_process::cond_tails::check::is_block_stmt(&commands[i]) {
            let mut stop = false;
            for sub in commands[i].subs_mut() {
                insert_before_breaks_of_loop(sub, loop_id, to_insert, clone_items);
                if !clone_items && count_breaks_of_loop(sub, loop_id) > 0 {
                    stop = true;
                    break;
                }
            }
            if stop {
                return;
            }
        }
        i += 1;
    }
}
