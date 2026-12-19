// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared conditional tail structuring on the IR
//! (FLEX-282 D3): port of Java
//! `structureSharedConditionalTails` (`Graph.java`,
//! legacy ports in `graph/graph/conditional_tails.rs`,
//! `one_loop_tail.rs`, `tail_checks.rs`). Runs at the
//! conversion boundary in place of the legacy call at
//! the tail of `Graph.translate`, before the IR final
//! passes (legacy order).

use super::cond_tails_check::is_block_stmt;
use super::cond_tails_nested::structure_nested_conditional_tail;
use super::cond_tails_one::structure_one_loop_tail;
use super::{Dialect, Stmt};

/// Structures shared conditional tails (Java
/// `structureSharedConditionalTails`). `root` is a
/// snapshot of the tree taken before the pass (Java
/// identity snapshot). New loop ids continue past the
/// largest retained loop/break id in the tree.
pub fn structure_shared_conditional_tails(stmts: &mut [Stmt], root: &[Stmt], dialect: Dialect) {
    let mut next_loop_id = max_loop_id(stmts, root) + 1;
    walk(stmts, root, &mut next_loop_id, dialect);
}

fn walk(commands: &mut [Stmt], root: &[Stmt], next_loop_id: &mut i64, dialect: Dialect) {
    let mut i = 0;
    while i < commands.len() {
        if is_block_stmt(&commands[i]) {
            let mut sub_index = 0usize;
            loop {
                let subs_len = commands[i].subs().len();
                if sub_index >= subs_len {
                    break;
                }
                {
                    let mut subs = commands[i].subs_mut();
                    walk(subs[sub_index], root, next_loop_id, dialect);
                }
                sub_index += 1;
            }
        }
        if !matches!(commands[i], Stmt::If { .. }) {
            i += 1;
            continue;
        }
        if structure_nested_conditional_tail(commands, i, root, next_loop_id, dialect) {
            i += 1;
            continue;
        }
        structure_one_loop_tail(commands, i, root, next_loop_id, dialect);
        i += 1;
    }
}

fn max_loop_id(stmts: &[Stmt], root: &[Stmt]) -> i64 {
    fn scan(stmts: &[Stmt], max: &mut i64) {
        for stmt in stmts {
            match stmt {
                Stmt::UniversalLoop { loop_id, .. }
                | Stmt::Break { loop_id, .. }
                | Stmt::Continue { loop_id, .. } => {
                    *max = (*max).max(*loop_id);
                }
                _ => {}
            }
            for sub in stmt.subs() {
                scan(sub, max);
            }
        }
    }
    let mut max = -1;
    scan(stmts, &mut max);
    scan(root, &mut max);
    max
}
