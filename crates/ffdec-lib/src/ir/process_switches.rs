// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch processing on the IR (step 7 flip;
//! port of legacy `Graph.processSwitches` in
//! `graph/graph/process_switches.rs`): converts
//! case-final continues of `last_loop_id` into breaks
//! of the switch loop and moves following commands
//! into the break case. Legacy index/mapping logic is
//! mirrored over grouped `SwitchCase`s.

use super::resolve_pops::is_exit_stmt;
use super::{ExprKind, Stmt, SwitchCase};

fn break_stmt(loop_id: i64) -> Stmt {
    Stmt::Break {
        label: None,
        script_end_return: false,
        loop_id,
    }
}

fn is_continue_or_exit(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Continue { .. }) || is_exit_stmt(stmt)
}

fn is_loop_control(stmt: &Stmt, loop_id: i64) -> bool {
    matches!(stmt, Stmt::Break { loop_id: id, .. } if *id == loop_id)
        || matches!(stmt, Stmt::Continue { loop_id: id, .. } if *id == loop_id)
}

fn is_default_value(stmt_index_value: &super::ExprRef) -> bool {
    stmt_index_value.kind == ExprKind::Default
}

/// Whether the mapped values of case `index` are only
/// defaults (Java `isDefaultOnlyCase`).
fn is_default_only_case(cases: &[SwitchCase], index: usize) -> bool {
    let case = &cases[index];
    !case.values.is_empty() && case.values.iter().all(is_default_value)
}

/// Count of breaks of `loop_id` anywhere in the switch
/// subtree (Java `getAllSubItemsRecursively` scan).
fn count_breaks(stmts: &[Stmt], loop_id: i64) -> usize {
    let mut count = 0;
    for stmt in stmts {
        if matches!(stmt, Stmt::Break { loop_id: id, .. } if *id == loop_id) {
            count += 1;
        }
        for sub in stmt.subs() {
            count += count_breaks(sub, loop_id);
        }
    }
    count
}

/// Processes switches (Java `processSwitches(List,
/// long)`).
pub fn process_switches_with_loop(list: &mut Vec<Stmt>, last_loop_id: i64, supports_labeled: bool) {
    let mut i = 0;
    while i < list.len() {
        if matches!(list[i], Stmt::Switch { .. }) {
            let mut taken = list.remove(i);
            let Stmt::Switch { cases, loop_id, .. } = &mut taken else {
                list.insert(i, taken);
                i += 1;
                continue;
            };
            process_one_switch(cases, *loop_id, list, i, last_loop_id, supports_labeled);
            list.insert(i, taken);
        } else if let Stmt::If { then_, els, .. } = &mut list[i] {
            process_switches_with_loop(then_, last_loop_id, supports_labeled);
            process_switches_with_loop(els, last_loop_id, supports_labeled);
        }
        i += 1;
    }
}

/// One switch (Java inline phases of `processSwitches`
/// for a `SwitchItem`); `list` currently lacks the
/// switch (it sits at index `i` logically).
fn process_one_switch(
    cases: &mut Vec<SwitchCase>,
    loop_id: i64,
    list: &mut Vec<Stmt>,
    i: usize,
    last_loop_id: i64,
    supports_labeled: bool,
) {
    let Some((break_count, break_case_index)) = switch_break_gates(cases, loop_id) else {
        return;
    };

    if break_count == 2 {
        if break_case_index <= 0 {
            return;
        }
        let prev = usize::try_from(break_case_index - 1).unwrap_or(0);
        if cases[prev].body.is_empty() {
            return;
        }
        let Some(Stmt::Break { loop_id: id, .. }) = cases[prev].body.last() else {
            return;
        };
        if *id != loop_id {
            return;
        }
        cases[prev].body.pop();
    }

    let mut has_continues = false;
    for case in cases.iter() {
        if let Some(Stmt::Continue { loop_id: id, .. }) = case.body.last()
            && *id == last_loop_id
        {
            has_continues = true;
        }
    }

    if has_continues
        && !supports_labeled
        && move_default_loop_control(cases, loop_id, last_loop_id, list, i, break_case_index)
    {
        return;
    }

    if has_continues {
        for case in cases.iter_mut() {
            let replace = matches!(
                case.body.last(),
                Some(Stmt::Continue { loop_id: id, .. }) if *id == last_loop_id
            );
            if replace {
                let at = case.body.len() - 1;
                case.body[at] = break_stmt(loop_id);
            }
        }
    }

    if has_continues && break_case_index > -1 && i < list.len() {
        let continue_on_end = list
            .last()
            .is_some_and(|item| matches!(item, Stmt::Continue { .. }));
        let size = list.len();
        let move_count = size - i - usize::from(continue_on_end);
        let mut to_add: Vec<Stmt> = Vec::new();
        for _ in 0..move_count {
            to_add.push(list.remove(i));
        }
        let target = &mut cases[usize::try_from(break_case_index).unwrap_or(0)].body;
        if matches!(target.last(), Some(Stmt::Break { .. })) {
            target.pop();
        }
        let to_add_is_exit_or_break = to_add
            .last()
            .is_some_and(|last| is_exit_stmt(last) || matches!(last, Stmt::Break { .. }));
        target.extend(to_add);
        if !to_add_is_exit_or_break {
            target.push(break_stmt(loop_id));
        }
    }
    fix_switch_end(cases, loop_id);
}

/// Break-count gates and break-case search of
/// [`process_one_switch`]; `None` bails out.
fn switch_break_gates(cases: &[SwitchCase], loop_id: i64) -> Option<(usize, i32)> {
    let break_count = cases.iter().fold(0usize, |count, case| {
        count + count_breaks(&case.body, loop_id)
    });
    if break_count > 2 {
        return None;
    }
    if let Some(last_commands) = cases.last().map(|case| &case.body) {
        if last_commands.is_empty() && break_count > 0 {
            return None;
        }
        if break_count > 0
            && !last_commands.is_empty()
            && !is_continue_or_exit(&last_commands[last_commands.len() - 1])
        {
            return None;
        }
    }

    let mut break_case_index: i32 = -1;
    for (c, case) in cases.iter().enumerate() {
        let commands = &case.body;
        if !commands.is_empty()
            && let Stmt::Break { loop_id: id, .. } = commands[commands.len() - 1]
            && commands.len() == 1
            && id == loop_id
        {
            break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
            break;
        }
        if c + 1 == cases.len()
            && (commands.is_empty() || !is_continue_or_exit(&commands[commands.len() - 1]))
        {
            break_case_index = i32::try_from(c).unwrap_or(i32::MAX);
            break;
        }
    }
    Some((break_count, break_case_index))
}

/// Default-case loop-control move of
/// [`process_one_switch`].
fn move_default_loop_control(
    cases: &mut Vec<SwitchCase>,
    loop_id: i64,
    last_loop_id: i64,
    list: &mut Vec<Stmt>,
    i: usize,
    break_case_index: i32,
) -> bool {
    if break_case_index <= -1
        || !is_default_only_case(cases, usize::try_from(break_case_index).unwrap_or(0))
    {
        return false;
    }
    let commands = &mut cases[usize::try_from(break_case_index).unwrap_or(0)].body;
    if let Some(last) = commands.last().cloned()
        && is_loop_control(&last, last_loop_id)
    {
        commands.pop();
        fix_switch_end(cases, loop_id);
        // Switch is out of the list; inserting at i
        // puts the command right after it on return.
        list.insert(i, last);
        return true;
    }
    false
}

/// Fixes switch ends (Java `fixSwitchEnd`): drops empty
/// default clauses and trailing case breaks.
#[expect(
    clippy::cognitive_complexity,
    reason = "flat dispatch kept together so every case is auditable in one place"
)]
pub fn fix_switch_end(cases: &mut Vec<SwitchCase>, loop_id: i64) {
    // Remove empty default clauses (Java breaks after
    // the first removal). Legacy walks flattened
    // case_values with a mapping; grouped cases walk
    // value slots in the same order.
    'outer: for case_index in 0..cases.len() {
        let mut value_index = 0;
        while value_index < cases[case_index].values.len() {
            let is_default = is_default_value(&cases[case_index].values[value_index]);
            if is_default {
                let mapped = case_index;
                let single_break = cases[mapped].body.len() == 1
                    && matches!(
                        &cases[mapped].body[0],
                        Stmt::Break { loop_id: id, .. } if *id == loop_id
                    );
                if single_break {
                    cases[case_index].values.remove(value_index);
                    let has_other = !cases[mapped].values.is_empty();
                    if !has_other {
                        cases.remove(mapped);
                        if case_index > 0 {
                            let prev_mapped = case_index - 1;
                            let last_is_control =
                                cases[prev_mapped].body.last().is_some_and(|last| {
                                    matches!(last, Stmt::Break { .. } | Stmt::Continue { .. })
                                        || is_exit_stmt(last)
                                });
                            if !last_is_control {
                                cases[prev_mapped].body.push(break_stmt(loop_id));
                            }
                        }
                    }
                    break 'outer;
                }
            }
            value_index += 1;
        }
    }

    // If the last is default-empty and alone, remove it.
    if let Some(last_case) = cases.last_mut()
        && matches!(
            last_case.body.last(),
            Some(Stmt::Break { loop_id: id, .. }) if *id == loop_id
        )
    {
        last_case.body.pop();
    }
    if cases.last().is_some_and(|case| case.body.is_empty()) {
        let last_index = cases.len() - 1;
        if let Some(at) = cases[last_index].values.iter().position(is_default_value) {
            let value_count = cases[last_index].values.len();
            cases[last_index].values.remove(at);
            if value_count == 1 {
                cases.pop();
            }
        }
    }

    // Remove last break from the last section.
    if let Some(last_case) = cases.last_mut()
        && matches!(
            last_case.body.last(),
            Some(Stmt::Break { loop_id: id, .. }) if *id == loop_id
        )
    {
        last_case.body.pop();
    }
}
