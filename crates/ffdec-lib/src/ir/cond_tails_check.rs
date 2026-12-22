// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tail-move checks for shared conditional tail
//! structuring (D3): IR ports of Java
//! `canMoveConditionalTail`, `canStructureNestedTail`
//! and `replaceTailJumps` (`Graph.java`, legacy ports
//! in `graph/graph/tail_checks.rs`). Statement identity
//! is the live-tree `Stmt` address (Java `==`); the
//! tree is unmoved during each walk.

use std::collections::{HashSet, VecDeque};

use super::final_passes::is_unconditional_transfer;
use super::{Dialect, Stmt};

/// Allocation identity of a statement in the live tree
/// (Java `==`).
pub(super) fn stmt_addr(stmt: &Stmt) -> usize {
    std::ptr::from_ref(stmt).cast::<()>() as usize
}

/// Whether the statement is a block kind (Java
/// `instanceof Block`): has structural sublists.
pub(super) fn is_block_stmt(stmt: &Stmt) -> bool {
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
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn can_move_conditional_tail(
    root: &[Stmt],
    branch: &Stmt,
    label_addr: usize,
    label_name: &str,
    jump_addr: usize,
    dialect: Dialect,
) -> bool {
    // Phase 1 over the root snapshot: structural counts.
    let mut definitions = 0;
    let mut references = 0;
    let mut visited: HashSet<usize> = HashSet::new();
    let mut pending: VecDeque<&Stmt> = root.iter().collect();
    while let Some(item) = pending.pop_front() {
        if !visited.insert(stmt_addr(item)) {
            if is_block_stmt(item) {
                return false;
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
                return false;
            }
            references += 1;
        }
        if is_block_stmt(item) {
            for sub in item.subs() {
                pending.extend(sub.iter());
            }
        }
    }
    if definitions != 1 || references != 1 {
        return false;
    }
    // Phase 2 over the live branch: only nested ifs, the
    // label, and the jump may appear.
    visited.clear();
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
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn can_structure_nested_tail(
    root: &[Stmt],
    label_name: &str,
    prefix: &[Stmt],
    dialect: Dialect,
) -> Option<usize> {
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
    if jump_count == 0 {
        return None;
    }
    // Root snapshot walk: exactly one definition, and
    // every goto to the label is a counted jump.
    let mut definitions = 0;
    let mut root_gotos = 0;
    visited.clear();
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
    if definitions == 1 && root_gotos == jump_count {
        Some(jump_count)
    } else {
        None
    }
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
