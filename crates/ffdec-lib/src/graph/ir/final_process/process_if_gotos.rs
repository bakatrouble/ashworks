// SPDX-License-Identifier: LGPL-3.0-or-later
//! If-goto processing on the IR (step
//! 6c): port of Java `Graph.processIfGotos`
//! (Graph.java:3263): merges branch gotos to the
//! same label into one goto after the if.
//! `all_gotos` carries the print-phase goto label
//! records (label-name matching mirrors the legacy
//! port's clone-based approximation); merged
//! labels are removed from it so the single-use
//! recount at the boundary matches upstream.

use crate::graph::ir::Stmt;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

fn goto_label(stmt: &Stmt) -> Option<String> {
    match stmt {
        Stmt::Goto { label, .. } => label.as_ref().map(ToString::to_string),
        _ => None,
    }
}

fn ends_with_goto(list: &[Stmt]) -> bool {
    matches!(list.last(), Some(Stmt::Goto { .. }))
}

/// Processes if-gotos (Java `processIfGotos`).
pub fn process_if_gotos(all_gotos: &mut Vec<Option<String>>, list: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < list.len() {
        if is_block_stmt(&list[i]) {
            for sub in list[i].subs_mut() {
                process_if_gotos(all_gotos, sub);
            }
        }
        if !matches!(list[i], Stmt::If { .. }) {
            i += 1;
            continue;
        }
        let both_end_goto = drop_after_both_goto_if(list, i);
        merge_branch_gotos(all_gotos, list, i, both_end_goto);
        pop_same_goto_after_if(list, i);
        i += 1;
    }
}

/// Phase 1 (Java, literal): both branches end in gotos
/// -> drop everything after the if; returns the flag.
fn drop_after_both_goto_if(list: &mut Vec<Stmt>, i: usize) -> bool {
    let both_end_goto = match &list[i] {
        Stmt::If { then_, els, .. } => ends_with_goto(then_) && ends_with_goto(els),
        _ => false,
    };
    if both_end_goto {
        while list.len() > i + 1 {
            list.remove(i + 1);
        }
    }
    both_end_goto
}

/// Phase 2: merge same-label branch gotos.
fn merge_branch_gotos(
    all_gotos: &mut Vec<Option<String>>,
    list: &mut Vec<Stmt>,
    i: usize,
    both_end_goto: bool,
) {
    if both_end_goto {
        let merge_info = match &list[i] {
            Stmt::If { then_, els, .. } => match (then_.last(), els.last()) {
                (Some(goto_true), Some(goto_false)) => {
                    let label_true = goto_label(goto_true);
                    let label_false = goto_label(goto_false);
                    let merged = match goto_true {
                        Stmt::Goto { body: Some(_), .. } => goto_true.clone(),
                        _ => goto_false.clone(),
                    };
                    Some((label_true, label_false, merged))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some((label_true, label_false, merged)) = merge_info
            && label_true.is_some()
            && label_true == label_false
        {
            if let Stmt::If { then_, els, .. } = &mut list[i] {
                then_.pop();
                els.pop();
            }
            list.insert(i + 1, merged);
            if let Some(label) = &label_true
                && let Some(pos) = all_gotos
                    .iter()
                    .position(|goto| goto.as_ref() == Some(label))
            {
                all_gotos.remove(pos);
            }
        }
    }
}

/// Phase 3: single-branch goto followed by the same
/// goto after the if.
fn pop_same_goto_after_if(list: &mut [Stmt], i: usize) {
    let phase3 = match &list[i] {
        Stmt::If { then_, els, .. } => !then_.is_empty() && els.is_empty() && ends_with_goto(then_),
        _ => false,
    };
    if phase3 && i + 1 < list.len() {
        let next_label = goto_label(&list[i + 1]);
        if let Some(next_label) = next_label {
            let Stmt::If { then_, .. } = &mut list[i] else {
                return;
            };
            let branch_label = then_.last().and_then(goto_label);
            if branch_label.as_ref() == Some(&next_label) {
                then_.pop();
            }
        }
    }
}
