// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tail-move checks for shared conditional tail
//! structuring (D3): IR ports of Java
//! `canMoveConditionalTail`, `canStructureNestedTail`
//! and `replaceTailJumps` (`Graph.java`, legacy ports
//! in `graph/graph/tail_checks.rs`). Statement identity
//! is the live-tree `Stmt` address (Java `==`); the
//! tree is unmoved during each walk.

use std::collections::{HashSet, VecDeque};

use crate::graph::ir::final_passes::is_unconditional_transfer;
use crate::graph::ir::{Dialect, Stmt};

/// Allocation identity of a statement in the live tree
/// (Java `==`).
pub(super) fn stmt_addr(stmt: &Stmt) -> usize {
    std::ptr::from_ref(stmt).cast::<()>() as usize
}

/// Whether the statement is a block kind (Java
/// `instanceof Block`): has structural sublists.
pub(crate) fn is_block_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::UniversalLoop { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::ForIn { .. }
            | Stmt::Switch { .. }
            | Stmt::Try { .. }
            | Stmt::With { .. }
            | Stmt::Package { .. }
            | Stmt::Block(_)
            | Stmt::Goto { .. }
            | Stmt::As2ForIn { .. }
            | Stmt::As2IfFrameLoaded { .. }
            | Stmt::As2TellTarget { .. }
    )
}

/// Whether the statement is an exit item for the tail
/// checks (legacy port `is_exit_item`: AVM2 return/throw
/// only, so AS2 dialect returns do not count).
fn is_exit_stmt(stmt: &Stmt, dialect: Dialect) -> bool {
    dialect == Dialect::As3 && matches!(stmt, Stmt::Return(_) | Stmt::Throw(_))
}

/// Collects live addresses of gotos to `label_name` in a
/// subtree (Java identity set for `replaceTailJumps`).
pub(super) fn collect_jump_addrs(items: &[Stmt], label_name: &str, out: &mut Vec<usize>) {
    for item in items {
        if let Stmt::Goto { label, .. } = item {
            if label.as_deref() == Some(label_name) {
                out.push(stmt_addr(item));
            }
            continue;
        }
        if is_block_stmt(item) {
            for sub in item.subs() {
                collect_jump_addrs(sub, label_name, out);
            }
        }
    }
}

/// Whether the shared tail can move (Java
/// `canMoveConditionalTail`).
pub(super) fn can_move_conditional_suffix(
    root: &[Stmt],
    branch: &Stmt,
    label_addr: usize,
    label_name: &str,
    jump_addr: usize,
    dialect: Dialect,
) -> bool {
    let Some(counts) = count_label_defs_refs(root, label_name) else {
        return false;
    };
    if counts != (1, 1) {
        return false;
    }
    branch_tail_ok(branch, label_addr, jump_addr, dialect)
}

/// Phase 1 of [`can_move_conditional_tail`]: structural
/// label/goto counts over the root snapshot.
fn count_label_defs_refs(root: &[Stmt], label_name: &str) -> Option<(usize, usize)> {
    let mut definitions = 0;
    let mut references = 0;
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<&Stmt> = root.iter().collect();
    while let Some(item) = pending.pop_front() {
        if !visited.insert(stmt_addr(item)) {
            if is_block_stmt(item) {
                return None;
            }
            continue;
        }
        if let Stmt::Label(name) = item
            && name.as_ref() == label_name
        {
            definitions += 1;
        }
        if let Stmt::Goto { label, body } = item
            && label.as_deref() == Some(label_name)
        {
            if body.is_some() {
                return None;
            }
            references += 1;
        }
        if is_block_stmt(item) {
            for sub in item.subs() {
                pending.extend(sub.iter());
            }
        }
    }
    Some((definitions, references))
}

/// Phase 2 of [`can_move_conditional_tail`]: only nested
/// ifs, the label, and the jump may appear in the branch.
fn branch_tail_ok(branch: &Stmt, label_addr: usize, jump_addr: usize, dialect: Dialect) -> bool {
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<&Stmt> = VecDeque::from([branch]);
    while let Some(item) = pending.pop_front() {
        let addr = stmt_addr(item);
        if !visited.insert(addr) {
            continue;
        }
        let is_if = matches!(item, Stmt::If { .. });
        if matches!(item, Stmt::Break { .. } | Stmt::Continue { .. })
            || is_exit_stmt(item, dialect)
            || (matches!(item, Stmt::Label(_)) && addr != label_addr)
            || (matches!(item, Stmt::Goto { .. }) && addr != jump_addr)
            || (is_block_stmt(item) && !is_if && addr != jump_addr)
        {
            return false;
        }
        if let Stmt::If { then_, els, .. } = item {
            pending.extend(then_.iter());
            pending.extend(els.iter());
        }
    }
    true
}

/// Whether a nested tail can be structured (Java
/// `canStructureNestedTail`).
pub(super) fn can_structure_nested_suffix(
    root: &[Stmt],
    label_name: &str,
    prefix: &[Stmt],
    dialect: Dialect,
) -> Option<usize> {
    let jump_count = count_prefix_jumps(prefix, label_name, dialect)?;
    if jump_count == 0 {
        return None;
    }
    let (definitions, root_gotos) = root_label_counts(root, label_name)?;
    if definitions == 1 && root_gotos == jump_count {
        Some(jump_count)
    } else {
        None
    }
}

/// Prefix-walk jump count of [`can_structure_nested_tail`].
fn count_prefix_jumps(prefix: &[Stmt], label_name: &str, dialect: Dialect) -> Option<usize> {
    let mut inner_loops: HashSet<i64> = HashSet::new();
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<&Stmt> = prefix.iter().collect();
    let mut jump_count = 0;
    while let Some(item) = pending.pop_front() {
        if !visited.insert(stmt_addr(item)) {
            return None;
        }
        if let Stmt::Goto { label, body } = item {
            if body.is_some() {
                return None;
            }
            if label.as_deref() == Some(label_name) {
                jump_count += 1;
            }
            continue;
        }
        let break_loop = match item {
            Stmt::Break { loop_id, .. } => Some(*loop_id),
            _ => None,
        };
        if matches!(item, Stmt::Label(_) | Stmt::Continue { .. })
            || is_exit_stmt(item, dialect)
            || break_loop.is_some_and(|id| !inner_loops.contains(&id))
        {
            return None;
        }
        if is_block_stmt(item) {
            if let Stmt::UniversalLoop { loop_id, .. } = item {
                inner_loops.insert(*loop_id);
            } else if !matches!(item, Stmt::If { .. }) {
                return None;
            }
            for sub in item.subs() {
                pending.extend(sub.iter());
            }
        }
    }
    Some(jump_count)
}

/// Root-snapshot label/goto counts of
/// [`can_structure_nested_tail`].
fn root_label_counts(root: &[Stmt], label_name: &str) -> Option<(usize, usize)> {
    let mut definitions = 0;
    let mut root_gotos = 0;
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<&Stmt> = root.iter().collect();
    while let Some(item) = pending.pop_front() {
        if !visited.insert(stmt_addr(item)) {
            let is_named_label = matches!(item, Stmt::Label(name) if name.as_ref() == label_name);
            let is_named_goto =
                matches!(item, Stmt::Goto { label, .. } if label.as_deref() == Some(label_name));
            if is_block_stmt(item) || is_named_label || is_named_goto {
                return None;
            }
            continue;
        }
        if let Stmt::Label(name) = item
            && name.as_ref() == label_name
        {
            definitions += 1;
        }
        if let Stmt::Goto { label, .. } = item
            && label.as_deref() == Some(label_name)
        {
            root_gotos += 1;
        }
        if is_block_stmt(item) {
            for sub in item.subs() {
                pending.extend(sub.iter());
            }
        }
    }
    Some((definitions, root_gotos))
}

/// Replaces tail jumps with breaks (Java
/// `replaceTailJumps`).
pub(super) fn replace_tail_jumps(commands: &mut [Stmt], jumps: &[usize], loop_id: i64) {
    for item in commands.iter_mut() {
        if jumps.contains(&stmt_addr(item)) {
            *item = Stmt::Break {
                label: None,
                script_end_return: false,
                loop_id,
            };
        } else if is_block_stmt(item) {
            for sub in item.subs_mut() {
                replace_tail_jumps(sub, jumps, loop_id);
            }
        }
    }
}

/// Re-exports the shared unconditional-transfer check
/// for the tail forms.
pub(super) fn unconditional_transfer(stmt: &Stmt, dialect: Dialect) -> bool {
    is_unconditional_transfer(stmt, dialect)
}
