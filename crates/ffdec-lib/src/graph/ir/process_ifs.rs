// SPDX-License-Identifier: LGPL-3.0-or-later
//! If processing on the IR (step 5b):
//! port of Java `Graph.processIfs` /
//! `checkContinueAtTheEnd` (Graph.java:3433). The
//! legacy fn remains for building-phase callers
//! (try assembly) until the print_graph cut
//! (step 7), mirroring the `makeAllCommands`
//! precedent in step 5a.
//!
//! The if statement is taken out of the list while
//! processing; Java list indices after it shift by
//! one (box-out index translation documented at
//! each site, as in the legacy port).

use super::Stmt;
use super::propagate_breaks::as_loop_id;
use super::resolve_pops::is_exit_stmt;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

fn continue_loop_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::Continue { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

fn break_loop_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::Break { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

fn is_break_or_exit(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Break { .. }) || is_exit_stmt(stmt)
}

fn is_exit_or_continue_or_break(stmt: &Stmt) -> bool {
    is_break_or_exit(stmt) || matches!(stmt, Stmt::Continue { .. })
}

/// Processes ifs (Java `processIfs`): hoists shared
/// continues/breaks out of branches and normalizes
/// branch control flow. Gated on `doNotProcessIfs`
/// upstream (first-pass bodies skip).
pub fn process_ifs(list: &mut Vec<Stmt>, do_not_process_ifs: bool) {
    if do_not_process_ifs {
        return;
    }
    let mut i = 0;
    while i < list.len() {
        if is_block_stmt(&list[i]) {
            let loop_id = as_loop_id(&list[i]);
            for sub in list[i].subs_mut() {
                process_ifs(sub, false);
                if let Some(loop_id) = loop_id {
                    check_continue_at_the_end(sub, loop_id);
                }
            }
        }
        if matches!(list[i], Stmt::If { .. }) {
            let mut taken = list.remove(i);
            let Stmt::If {
                cond, then_, els, ..
            } = &mut taken
            else {
                list.insert(i, taken);
                i += 1;
                continue;
            };
            process_one_if(cond, then_, els, list, i);
            list.insert(i, taken);
        }
        i += 1;
    }
}

/// One if item (Java inline phases of `processIfs`);
/// `list` currently lacks the if (logically at
/// index `i`), so Java index `i+1` maps to Rust
/// index `i`, `i+2` to `i+1`.
fn process_one_if(
    cond: &mut super::ExprRef,
    then_: &mut Vec<Stmt>,
    els: &mut Vec<Stmt>,
    list: &mut Vec<Stmt>,
    i: usize,
) {
    // Both branches end with continue of the same
    // loop: hoist onFalse's continue after the if.
    if !then_.is_empty()
        && !els.is_empty()
        && continue_loop_id(&then_[then_.len() - 1]) == continue_loop_id(&els[els.len() - 1])
        && continue_loop_id(&then_[then_.len() - 1]).is_some()
    {
        let moved = els.remove(els.len() - 1);
        list.insert(i, moved);
    }

    // Next item is continue and onTrue ends with the
    // same continue (onFalse empty): drop the
    // in-branch one.
    if i < list.len()
        && let Some(next_id) = continue_loop_id(&list[i])
        && els.is_empty()
        && !then_.is_empty()
        && continue_loop_id(&then_[then_.len() - 1]) == Some(next_id)
    {
        then_.pop();
    }

    // onFalse ends exit/break and onTrue ends
    // continue: hoist the continue after the if.
    if !then_.is_empty()
        && !els.is_empty()
        && is_break_or_exit(&els[els.len() - 1])
        && matches!(&then_[then_.len() - 1], Stmt::Continue { .. })
    {
        let moved = then_.remove(then_.len() - 1);
        list.insert(i, moved);
    }

    // onTrue ends exit/continue/break: move onFalse
    // after.
    if !then_.is_empty() && !els.is_empty() && is_exit_or_continue_or_break(&then_[then_.len() - 1])
    {
        let on_false_items = std::mem::take(els);
        for (offset, item) in on_false_items.into_iter().enumerate() {
            list.insert(i + offset, item);
        }
    }

    apply_if_tail_rules(cond, then_, els, list, i);
}

/// Tail rules of [`process_one_if`].
fn apply_if_tail_rules(
    cond: &mut super::ExprRef,
    then_: &mut Vec<Stmt>,
    els: &mut Vec<Stmt>,
    list: &mut Vec<Stmt>,
    i: usize,
) {
    // Prefer continue/return/throw/break in onTrue.
    if !els.is_empty()
        && is_exit_or_continue_or_break(&els[els.len() - 1])
        && !matches!(&els[els.len() - 1], Stmt::ScriptEnd(_))
        && (then_.is_empty() || !is_exit_or_continue_or_break(&then_[then_.len() - 1]))
    {
        *cond = super::query::invert(cond);
        let old_on_true = std::mem::take(then_);
        *then_ = std::mem::take(els);
        // els now empty (taken above).
        for (offset, item) in old_on_true.into_iter().enumerate() {
            list.insert(i + offset, item);
        }
    }

    // Next item is break, onFalse empty, onTrue ends
    // continue. (Java guards `!onTrue.isEmpty()`
    // before indexing its last item,
    // Graph.java:3550-3551.)
    if i < list.len()
        && matches!(list[i], Stmt::Break { .. })
        && els.is_empty()
        && !then_.is_empty()
        && continue_loop_id(&then_[then_.len() - 1]).is_some()
    {
        *cond = super::query::invert(cond);
        let old_on_true = std::mem::take(then_);
        for (offset, item) in old_on_true.into_iter().enumerate() {
            list.insert(i + 1 + offset, item);
        }
        let break_item = list.remove(i);
        then_.push(break_item);
    }

    // Last item exit/break, onFalse empty, onTrue
    // ends continue: swap branches and move
    // following items in.
    if i < list.len()
        && list.last().is_some_and(is_break_or_exit)
        && els.is_empty()
        && !then_.is_empty()
        && matches!(&then_[then_.len() - 1], Stmt::Continue { .. })
    {
        *cond = super::query::invert(cond);
        let mut on_true_items: Vec<Stmt> = list.drain(i..).collect();
        let old_on_true = std::mem::take(then_);
        for (offset, item) in old_on_true.into_iter().enumerate() {
            list.insert(i + offset, item);
        }
        then_.append(&mut on_true_items);
    }

    // Duplicated continue/break right after the if.
    if i < list.len() && els.is_empty() && !then_.is_empty() {
        if continue_loop_id(&then_[then_.len() - 1]).is_some()
            && continue_loop_id(&then_[then_.len() - 1]) == continue_loop_id(&list[i])
        {
            then_.pop();
        }
        // Java re-reads onTrue's last here (would
        // throw if the pop emptied it); guarded.
        if !then_.is_empty()
            && break_loop_id(&then_[then_.len() - 1]).is_some()
            && break_loop_id(&then_[then_.len() - 1]) == break_loop_id(&list[i])
        {
            then_.pop();
        }
    }
}

/// Checks continue at the end of a block and
/// removes it when from the nearest loop (Java
/// `checkContinueAtTheEnd`). The removal loop
/// removes while iterating (skipping elements) —
/// replicated literally.
pub(crate) fn check_continue_at_the_end(commands: &mut Vec<Stmt>, loop_id: i64) {
    if commands.is_empty() {
        return;
    }
    let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
    while index >= 0 {
        let item = &commands[usize::try_from(index).unwrap_or(0)];
        if matches!(item, Stmt::Continue { .. } | Stmt::Break { .. }) {
            index -= 1;
            continue;
        }
        break;
    }
    if index < i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1 {
        let mut k = usize::try_from((index + 2).max(0)).unwrap_or(0);
        while k < commands.len() {
            commands.remove(k);
            k += 1;
        }
    }
    if !commands.is_empty() && continue_loop_id(&commands[commands.len() - 1]) == Some(loop_id) {
        commands.pop();
    }
}
