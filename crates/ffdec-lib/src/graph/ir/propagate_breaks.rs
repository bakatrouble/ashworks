// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break propagation on the IR (step 5a):
//! port of Java `Graph.propagateBreaks` (switch
//! part), `changeBreakToBreak`, and the whole-tree
//! break rename (Java `getBreaks()` live mutation).
//! The loop part lives in `propagate_loops`. Legacy
//! semantics follow the former Rust port
//! (`graph/graph/propagate_breaks.rs`), itself a
//! faithful restructure of the Java walk.

use super::Stmt;
use super::resolve_pops::is_exit_stmt;
use crate::graph::ir::final_process::breaks::fix_switch_end;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

/// Loop id for the Java `instanceof LoopItem` family
/// (`While`/`DoWhile`/`For`/`UniversalLoop`/`Switch`;
/// legacy `as_loop_item` set — notably not `ForIn`).
pub(super) fn as_loop_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::While { loop_id, .. }
        | Stmt::UniversalLoop { loop_id, .. }
        | Stmt::DoWhile { loop_id, .. }
        | Stmt::For { loop_id, .. }
        | Stmt::Switch { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

/// Propagates breaks through switches and loops
/// (Java `propagateBreaks`).
pub fn propagate_breaks(list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        if is_block_stmt(&list[i]) {
            for sub in list[i].subs_mut() {
                propagate_breaks(sub);
            }
        }
        if matches!(list[i], Stmt::Switch { .. }) {
            propagate_switch_breaks(list, i);
        }
        super::propagate_loops::propagate_loop_breaks(list, i);
        i += 1;
    }
}

/// Switch part of `propagateBreaks` for the switch
/// at `list[index]` (Java Graph.java:1990-2133).
fn propagate_switch_breaks(list: &mut [Stmt], index: usize) {
    let (sw_loop_id, case_count) = match &list[index] {
        Stmt::Switch { cases, loop_id, .. } => (*loop_id, cases.len()),
        _ => return,
    };
    if case_count == 0 {
        return;
    }
    let last_empty = match &list[index] {
        Stmt::Switch { cases, .. } => cases[case_count - 1].body.is_empty(),
        _ => return,
    };
    if last_empty {
        return;
    }

    for h in 0..case_count {
        let has_break = {
            let Stmt::Switch { cases, .. } = &list[index] else {
                return;
            };
            let com = &cases[h].body;
            if com.is_empty() {
                continue;
            }
            let has_break = matches!(
                com.last(),
                Some(Stmt::Break { loop_id, .. }) if *loop_id == sw_loop_id
            );
            if h + 1 != case_count && !has_break {
                continue;
            }
            has_break
        };
        // Java copies the case list minus a trailing
        // break (shallow: items shared). The port pops
        // the trailing break from the live list instead,
        // processes the last-command path, then restores.
        let mut com = match &mut list[index] {
            Stmt::Switch { cases, .. } => std::mem::take(&mut cases[h].body),
            _ => return,
        };
        let popped_break = if has_break { com.pop() } else { None };
        propagate_last_path(&mut com, sw_loop_id);
        if let Some(br) = popped_break {
            com.push(br);
        }
        match &mut list[index] {
            Stmt::Switch { cases, .. } => cases[h].body = com,
            _ => return,
        }
    }

    // Remove breaks of the switch in last commands of the
    // last case.
    match &mut list[index] {
        Stmt::Switch { cases, .. } => {
            let last_idx = cases.len() - 1;
            remove_switch_breaks_last(&mut cases[last_idx].body, sw_loop_id);
        }
        _ => return,
    }
    // Inner switch in last case: retarget outer breaks.
    let inner_switch_loop_id = match &list[index] {
        Stmt::Switch { cases, .. } => {
            let last_case = &cases[case_count - 1].body;
            match last_case.last() {
                Some(Stmt::Switch { loop_id, .. }) => Some(*loop_id),
                _ => None,
            }
        }
        _ => return,
    };
    if let Some(inner_id) = inner_switch_loop_id {
        let Stmt::Switch { cases, .. } = &mut list[index] else {
            return;
        };
        let last_idx = cases.len() - 1;
        let Some(inner) = cases[last_idx].body.last_mut() else {
            return;
        };
        rename_breaks_tree(inner, sw_loop_id, inner_id);
    }
}

/// Java todos walk over the last-command path of
/// `list` (switch loop A): loop items transform,
/// blocks descend into subs (only the last sub for
/// switches).
fn propagate_last_path(list: &mut [Stmt], sw_loop_id: i64) {
    let Some(last_index) = list.len().checked_sub(1) else {
        return;
    };
    if as_loop_id(&list[last_index]).is_some() {
        propagate_inner_loop_last(list, last_index, sw_loop_id);
        return;
    }
    if is_block_stmt(&list[last_index]) {
        let last_is_switch = matches!(list[last_index], Stmt::Switch { .. });
        let subs = list[last_index].subs_mut();
        let sub_count = subs.len();
        for (sub_idx, sub) in subs.into_iter().enumerate() {
            if last_is_switch && sub_idx + 1 != sub_count {
                continue;
            }
            propagate_last_path(sub, sw_loop_id);
        }
    }
}

/// Loop-item transform of the last-command path
/// (switch loop A bodies).
fn propagate_inner_loop_last(list: &mut [Stmt], last_index: usize, sw_loop_id: i64) {
    if matches!(list[last_index], Stmt::Switch { .. }) {
        let inner_loop_id = as_loop_id(&list[last_index]).unwrap_or(-1);
        let case_count = match &list[last_index] {
            Stmt::Switch { cases, .. } => cases.len(),
            _ => 0,
        };
        for k in 0..case_count {
            let is_control = match &list[last_index] {
                Stmt::Switch { cases, .. } => {
                    let case = &cases[k].body;
                    if case.is_empty() {
                        continue;
                    }
                    let tail_item = &case[case.len() - 1];
                    matches!(tail_item, Stmt::Break { .. } | Stmt::Continue { .. })
                        || is_exit_stmt(tail_item)
                }
                _ => false,
            };
            let applies = is_control || k + 1 == case_count;
            if applies && let Stmt::Switch { cases, .. } = &mut list[last_index] {
                change_break_to_break(&mut cases[k].body, sw_loop_id, inner_loop_id);
            }
        }
        fix_switch_end(&mut list[last_index]);
        return;
    }
    // Non-switch loop: retarget breaks in its body.
    let inner_loop_id = as_loop_id(&list[last_index]).unwrap_or(-1);
    match &mut list[last_index] {
        Stmt::While { body, .. }
        | Stmt::UniversalLoop { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. } => {
            change_break_to_break(body, sw_loop_id, inner_loop_id);
        }
        _ => {}
    }
    if matches!(list[last_index], Stmt::UniversalLoop { .. }) {
        // Universal loop whose body starts with an
        // exit-if becomes a while (Java inlined phase:
        // detect-while over the body's first command).
        let detected_cond = match &list[last_index] {
            Stmt::UniversalLoop { body, .. } => body.first().and_then(|first| {
                let Stmt::If {
                    cond, then_, els, ..
                } = first
                else {
                    return None;
                };
                if !els.is_empty() || then_.len() != 1 {
                    return None;
                }
                match &then_[0] {
                    Stmt::Break { loop_id, .. } if *loop_id == inner_loop_id => Some(cond.clone()),
                    _ => None,
                }
            }),
            _ => None,
        };
        if let Some(cond) = detected_cond {
            let (mut body, label, line) = match &mut list[last_index] {
                Stmt::UniversalLoop {
                    body, label, line, ..
                } => (std::mem::take(body), *label, *line),
                _ => return,
            };
            body.remove(0);
            list[last_index] = Stmt::While {
                cond: vec![super::query::invert(&cond)],
                body,
                label,
                line,
                loop_id: inner_loop_id,
            };
        }
    }
}

/// Loop B: removes trailing switch breaks along the
/// last command path.
fn remove_switch_breaks_last(list: &mut Vec<Stmt>, sw_loop_id: i64) {
    let Some(last_index) = list.len().checked_sub(1) else {
        return;
    };
    if matches!(
        &list[last_index],
        Stmt::Break { loop_id, .. } if *loop_id == sw_loop_id
    ) {
        list.pop();
        return;
    }
    if as_loop_id(&list[last_index]).is_some() {
        return;
    }
    if is_block_stmt(&list[last_index]) {
        for sub in list[last_index].subs_mut() {
            remove_switch_breaks_last(sub, sw_loop_id);
        }
    }
}

/// Changes break targets in a list (Java
/// `changeBreakToBreak`).
pub(super) fn change_break_to_break(items: &mut [Stmt], from: i64, to: i64) {
    for item in items.iter_mut() {
        if is_block_stmt(item) {
            for sub in item.subs_mut() {
                change_break_to_break(sub, from, to);
            }
        }
        if let Stmt::Break { loop_id, .. } = item
            && *loop_id == from
        {
            *loop_id = to;
        }
    }
}

/// Renames breaks targeting `from` to `to` in the
/// whole statement tree (Java `getBreaks()` live
/// mutation). Breaks live only in statement lists,
/// so no expression descent is needed (the legacy
/// walk's `IfItem.expression` descent cannot reach
/// a break statement form).
pub(super) fn rename_breaks_tree(stmt: &mut Stmt, from: i64, to: i64) {
    if let Stmt::Break { loop_id, .. } = stmt {
        if *loop_id == from {
            *loop_id = to;
        }
        return;
    }
    for sub in stmt.subs_mut() {
        for child in sub {
            rename_breaks_tree(child, from, to);
        }
    }
}
