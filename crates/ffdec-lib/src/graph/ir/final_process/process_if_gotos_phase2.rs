// SPDX-License-Identifier: LGPL-3.0-or-later
//! If-goto processing phase 2 on the IR
//! (step 6d): port of Java
//! `Graph.processIfGotos2` (Graph.java:3192):
//! pulls label targets out of already-processed
//! blocks to just after their gotos.
//!
//! The legacy port addressed lists by index path
//! from the root (substitute for Java live list
//! references): moves between lists shift sibling
//! indices, so recorded paths can go stale; stale
//! paths skip instead of panicking (documented
//! approximation carried over from the legacy
//! port).

use std::collections::HashSet;

use crate::graph::ir::Stmt;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;
use crate::graph::ir::resolve_pops::is_exit_stmt;

/// Path from the root list to a nested list: flat
/// `[item_index, sub_index, ...]` steps.
type ListPath = Vec<usize>;

fn list_ref_at<'a>(root: &'a Vec<Stmt>, path: &[usize]) -> Option<&'a Vec<Stmt>> {
    let mut current = root;
    for step in path.chunks(2) {
        let (item_index, sub_index) = (step.first().copied()?, step.get(1).copied()?);
        let item = current.get(item_index)?;
        current = item.subs().get(sub_index)?;
    }
    Some(current)
}

fn list_mut_at<'a>(root: &'a mut Vec<Stmt>, path: &[usize]) -> Option<&'a mut Vec<Stmt>> {
    let mut current = root;
    for step in path.chunks(2) {
        let (item_index, sub_index) = (step.first().copied()?, step.get(1).copied()?);
        let item = current.get_mut(item_index)?;
        current = item.subs_mut().into_iter().nth(sub_index)?;
    }
    Some(current)
}

/// Processes if-gotos phase 2 (Java
/// `processIfGotos2` entry).
pub fn process_if_gotos2(root_list: &mut Vec<Stmt>) {
    let mut already_processed_blocks: Vec<ListPath> = Vec::new();
    process_if_gotos2_at(root_list, &[], &mut already_processed_blocks);
}

fn process_if_gotos2_at(
    root: &mut Vec<Stmt>,
    path: &[usize],
    already_processed_blocks: &mut Vec<ListPath>,
) {
    let mut i = 0;
    // A stale `path` (ancestor indices shifted
    // by an earlier move) ends this list's walk.
    while let Some(current_len) = list_mut_at(root, path).map(|list| list.len()) {
        if i >= current_len {
            break;
        }
        // Recurse into block subs first (Java order).
        let sub_count = {
            let Some(current) = list_mut_at(root, path) else {
                break;
            };
            if current.get(i).is_some_and(is_block_stmt) {
                current[i].subs().len()
            } else {
                0
            }
        };
        for sub_idx in 0..sub_count {
            let mut child_path = path.to_vec();
            child_path.push(i);
            child_path.push(sub_idx);
            process_if_gotos2_at(root, &child_path, already_processed_blocks);
        }
        // Goto handling (re-read item: recursion may
        // have shifted this list's contents).
        let goto_label = {
            let Some(current) = list_mut_at(root, path) else {
                break;
            };
            if i >= current.len() {
                break;
            }
            match &current[i] {
                Stmt::Goto { label, .. } => label.clone(),
                _ => None,
            }
        };
        let Some(goto_label) = goto_label else {
            i += 1;
            continue;
        };
        move_goto_into_block(root, path, i, &goto_label, already_processed_blocks);
        i += 1;
    }
    already_processed_blocks.push(path.to_vec());
}

/// Moves the goto at `path[i]` into the first
/// already-processed block carrying its label,
/// swapping the labelled tail into this list.
fn move_goto_into_block(
    root: &mut Vec<Stmt>,
    path: &[usize],
    i: usize,
    goto_label: &str,
    already_processed_blocks: &[ListPath],
) {
    let already_snapshot = already_processed_blocks.to_vec();
    for blk_path in &already_snapshot {
        // Stale recorded paths are skipped (see
        // module doc).
        let Some(blk) = list_ref_at(root, blk_path) else {
            continue;
        };
        let label_index = blk
            .iter()
            .position(|item| matches!(item, Stmt::Label(name) if name.as_ref() == goto_label));
        let Some(label_index) = label_index else {
            continue;
        };
        let blk_last_is_exit = blk.last().is_some_and(is_exit_stmt);
        if blk_last_is_exit
            && !contains_command_list(root, blk_path, label_index, path)
            && list_mut_at(root, path).is_some()
        {
            // Move blk[label_index..] into this
            // list after the goto, then the goto
            // into blk. Both paths resolved above;
            // re-resolve per step and bail out
            // (restoring drained items) if stale.
            let mut moved: Option<Vec<Stmt>> = Some({
                let Some(blk) = list_mut_at(root, blk_path) else {
                    return;
                };
                if label_index > blk.len() {
                    return;
                }
                blk.drain(label_index..).collect()
            });
            let mut goto_stmt: Option<Stmt> = None;
            {
                if let Some(current) = list_mut_at(root, path)
                    && i < current.len()
                    && let Some(items) = moved.take()
                {
                    for (offset, item) in items.into_iter().enumerate() {
                        current.insert(i + 1 + offset, item);
                    }
                    goto_stmt = Some(current.remove(i));
                }
            }
            if let Some(goto_stmt) = goto_stmt {
                if let Some(blk) = list_mut_at(root, blk_path) {
                    let at = label_index.min(blk.len());
                    blk.insert(at, goto_stmt);
                }
            } else {
                // Current list went stale: restore
                // the drained items to blk.
                if let Some(items) = moved
                    && let Some(blk) = list_mut_at(root, blk_path)
                {
                    for (offset, item) in items.into_iter().enumerate() {
                        let at = (label_index + offset).min(blk.len());
                        blk.insert(at, item);
                    }
                }
                return;
            }
        }
        return;
    }
}

/// Whether `target` list is reachable from
/// `commands` at/after `start_index` (Java
/// `containsCommandList`): identity is path
/// equality.
#[must_use]
pub fn contains_command_list(
    root: &Vec<Stmt>,
    start_path: &[usize],
    start_index: usize,
    target_path: &[usize],
) -> bool {
    let mut visited: HashSet<ListPath> = HashSet::new();
    let mut pending: Vec<ListPath> = vec![start_path.to_vec()];
    while let Some(current_path) = pending.pop() {
        if current_path == target_path {
            return true;
        }
        if !visited.insert(current_path.clone()) {
            continue;
        }
        let from = if current_path == start_path {
            start_index
        } else {
            0
        };
        // Stale paths contribute no sublists.
        let Some(current) = list_ref_at(root, &current_path) else {
            continue;
        };
        for (offset, stmt) in current[from..].iter().enumerate() {
            let idx = from + offset;
            if is_block_stmt(stmt) {
                for sub_idx in 0..stmt.subs().len() {
                    let mut sub_path = current_path.clone();
                    sub_path.push(idx);
                    sub_path.push(sub_idx);
                    pending.push(sub_path);
                }
            }
        }
    }
    false
}
