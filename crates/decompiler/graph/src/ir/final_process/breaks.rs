// SPDX-License-Identifier: LGPL-3.0-or-later
//! Redundant break/continue elimination on the IR
//! (D3): ports of Java
//! `removeTrailingContinues`, `eliminateRedundantLabeledBreaks`,
//! `changeContinueToBreak` and `fixSwitchEnd` (legacy
//! ports in `graph/graph/eliminate_breaks.rs`,
//! `change_breaks.rs`, `process_switches.rs`).

use std::collections::HashSet;

use crate::ir::final_process::cond_tails::check::is_block_stmt;
use crate::ir::final_process::{is_loop_stmt, loop_stmt_id};
use crate::ir::{ExprKind, Stmt, SwitchCase};

/// Removes redundant continues at loop-body ends (Java
/// `removeTrailingContinues`).
pub fn remove_trailing_continues(list: &mut [Stmt]) {
    for item in list.iter_mut() {
        if is_block_stmt(item) {
            for sub in item.subs_mut() {
                remove_trailing_continues(sub);
            }
        }
        let Some(loop_id) = loop_stmt_id(item).filter(|_| is_loop_stmt(item)) else {
            continue;
        };
        let (Stmt::While { body, .. }
        | Stmt::UniversalLoop { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }) = item
        else {
            continue;
        };
        if body.last().is_some_and(
            |last| matches!(last, Stmt::Continue { loop_id: id, .. } if *id == loop_id),
        ) {
            body.pop();
        }
    }
}

/// Eliminates redundant labeled breaks (Java
/// `eliminateRedundantLabeledBreaks`).
pub fn eliminate_redundant_labeled_breaks<S: std::hash::BuildHasher + Clone>(
    commands: &mut [Stmt],
    end_targets: &HashSet<i64, S>,
    loop_id: Option<i64>,
    exit_targets: &HashSet<i64, S>,
) {
    let mut continuation_targets: HashSet<i64, S> = end_targets.clone();
    let mut index = i32::try_from(commands.len()).unwrap_or(i32::MAX) - 1;
    while index >= 0 {
        let i = usize::try_from(index).unwrap_or(0);
        if let Stmt::Break {
            label,
            loop_id: br_loop_id,
            ..
        } = &mut commands[i]
        {
            if let Some(current_loop_id) = loop_id
                && exit_targets.contains(br_loop_id)
            {
                *br_loop_id = current_loop_id;
                // Retargeted to the enclosing loop: plain break.
                *label = None;
            }
            let break_loop_id = *br_loop_id;
            continuation_targets.clear();
            continuation_targets.insert(break_loop_id);
            if loop_id == Some(break_loop_id) {
                continuation_targets.extend(exit_targets.iter().copied());
            }
            index -= 1;
            continue;
        }
        if matches!(commands[i], Stmt::Switch { .. }) {
            let switch_loop_id = loop_stmt_id(&commands[i]).unwrap_or(0);
            let switch_exit_targets = continuation_targets.clone();
            let case_count = match &commands[i] {
                Stmt::Switch { cases, .. } => cases.len(),
                _ => unreachable!("checked above"),
            };
            for c in 0..case_count {
                let mut case_end_targets: HashSet<i64, S> =
                    HashSet::with_hasher(continuation_targets.hasher().clone());
                if c + 1 == case_count {
                    case_end_targets.insert(switch_loop_id);
                    case_end_targets.extend(switch_exit_targets.iter().copied());
                }
                let Stmt::Switch { cases, .. } = &mut commands[i] else {
                    unreachable!("checked above");
                };
                let mut case_commands = std::mem::take(&mut cases[c].body);
                eliminate_redundant_labeled_breaks(
                    &mut case_commands,
                    &case_end_targets,
                    Some(switch_loop_id),
                    &switch_exit_targets,
                );
                cases[c].body = case_commands;
            }
            fix_switch_end(&mut commands[i]);
        } else if matches!(commands[i], Stmt::If { .. }) {
            let Stmt::If { then_, els, .. } = &mut commands[i] else {
                unreachable!("checked above");
            };
            let mut on_true = std::mem::take(then_);
            let mut on_false = std::mem::take(els);
            eliminate_redundant_labeled_breaks(
                &mut on_true,
                &continuation_targets,
                loop_id,
                exit_targets,
            );
            eliminate_redundant_labeled_breaks(
                &mut on_false,
                &continuation_targets,
                loop_id,
                exit_targets,
            );
            let Stmt::If { then_, els, .. } = &mut commands[i] else {
                unreachable!("checked above");
            };
            *then_ = on_true;
            *els = on_false;
        } else if is_block_stmt(&commands[i]) {
            let nested_loop_id = loop_stmt_id(&commands[i]);
            for sub in commands[i].subs_mut() {
                eliminate_redundant_labeled_breaks(
                    sub,
                    &HashSet::new(),
                    nested_loop_id,
                    &HashSet::new(),
                );
            }
        }
        continuation_targets.clear();
        index -= 1;
    }
}

/// Changes continues to breaks in a list (Java
/// `changeContinueToBreak`).
pub fn change_continue_to_break(items: &mut [Stmt], continue_loop_id: i64, break_loop_id: i64) {
    for item in items.iter_mut() {
        if is_block_stmt(item) {
            let is_switch = matches!(item, Stmt::Switch { .. });
            for sub in item.subs_mut() {
                change_continue_to_break(sub, continue_loop_id, break_loop_id);
            }
            if is_switch {
                fix_switch_end(item);
            }
        }
        if let Stmt::Continue { label, loop_id, .. } = item
            && *loop_id == continue_loop_id
        {
            let had_label = label.is_some();
            *item = Stmt::Break {
                label: had_label.then_some(break_loop_id),
                script_end_return: false,
                loop_id: break_loop_id,
            };
        }
    }
}

/// Fixes switch ends (Java `fixSwitchEnd`): drops empty
/// default clauses and trailing case breaks. Grouped-case
/// form of the legacy values/mapping model.
pub fn fix_switch_end(stmt: &mut Stmt) {
    let Stmt::Switch { cases, loop_id, .. } = stmt else {
        return;
    };
    let loop_id = *loop_id;
    remove_empty_default_clause(cases, loop_id);
    pop_last_switch_break(cases, loop_id);
    remove_lone_empty_default(cases);
    pop_last_switch_break(cases, loop_id);
}

/// Removes one empty default clause (Java breaks after
/// the first removal).
fn remove_empty_default_clause(cases: &mut Vec<SwitchCase>, loop_id: i64) {
    let mut flat: Vec<(usize, usize)> = Vec::new();
    for (ci, case) in cases.iter().enumerate() {
        for (vi, _) in case.values.iter().enumerate() {
            flat.push((ci, vi));
        }
    }
    for (flat_pos, &(ci, vi)) in flat.iter().enumerate() {
        if !matches!(cases[ci].values[vi].kind, ExprKind::Default) {
            continue;
        }
        let body_is_single_switch_break = matches!(
            cases[ci].body.as_slice(),
            [Stmt::Break { loop_id: id, .. }] if *id == loop_id
        );
        if !body_is_single_switch_break {
            continue;
        }
        // Previous flattened value's case (before removal).
        let prev_case: Option<usize> = if flat_pos > 0 {
            Some(flat[flat_pos - 1].0)
        } else {
            None
        };
        cases[ci].values.remove(vi);
        if cases[ci].values.is_empty() {
            cases.remove(ci);
            if let Some(pc) = prev_case {
                // Index shift: prev case is before the removed
                // one in all reachable shapes (same or earlier).
                let prev_idx = if pc < ci { pc } else { pc - 1 };
                if let Some(prev) = cases.get_mut(prev_idx) {
                    let last_is_control = prev.body.last().is_some_and(|last| {
                        matches!(last, Stmt::Break { .. } | Stmt::Continue { .. })
                            || is_exit_stmt(last)
                    });
                    if !last_is_control {
                        prev.body.push(Stmt::Break {
                            label: None,
                            script_end_return: false,
                            loop_id,
                        });
                    }
                }
            }
        }
        break;
    }
}

/// Pops a trailing switch break from the last case.
fn pop_last_switch_break(cases: &mut [SwitchCase], loop_id: i64) {
    if let Some(lastc) = cases.last_mut()
        && matches!(lastc.body.last(), Some(Stmt::Break { loop_id: id, .. }) if *id == loop_id)
    {
        lastc.body.pop();
    }
}

/// Removes the last case when it is a lone empty default.
fn remove_lone_empty_default(cases: &mut Vec<SwitchCase>) {
    if cases.last().is_some_and(|c| c.body.is_empty())
        && let Some(lastc) = cases.last_mut()
        && let Some(dpos) = lastc
            .values
            .iter()
            .position(|v| matches!(v.kind, ExprKind::Default))
    {
        lastc.values.remove(dpos);
        if lastc.values.is_empty() {
            cases.pop();
        }
    }
}
/// Whether the statement is an exit item (legacy port
/// `is_exit_item` list: AVM2 return/throw/script-end).
fn is_exit_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Return(_) | Stmt::Throw(_) | Stmt::ScriptEnd(_))
}
