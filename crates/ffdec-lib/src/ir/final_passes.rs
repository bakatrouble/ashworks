// SPDX-License-Identifier: LGPL-3.0-or-later
//! Final statement passes on the IR (FLEX-282, cut moved
//! before the last legacy passes of `Graph.translate`):
//! `removeUnreachableCommands` (`Graph.java:1579`),
//! `removeUnreadSetTemporaries` (`Graph.java:1730`) and
//! `handleSetTemporaryDeclarations` (`Graph.java:1873`),
//! ported from the deleted legacy implementations in
//! `graph/graph/tail_checks.rs`, `pops_temporaries.rs` and
//! `set_temporary_declarations.rs`. Unconditional-transfer
//! semantics mirror the port's `is_exit_item` list
//! (`graph/model/exit_item.rs`): AVM2 return/throw items
//! register as exits; AS2 `ReturnActionItem` /
//! `ThrowActionItem` implement Java `ExitItem` but are not
//! in the port list yet, so AS2 dialect keeps them
//! non-transferring exactly as the legacy passes behaved.

use std::collections::HashSet;

use super::temp_reads::collect_temp_reads_list;
use super::temp_walk::{
    collect_nested_temps, collect_nested_temps_in_expr, has_side_effect_memo, temp_decl_header,
};
use super::{Dialect, Expr, ExprKind, ExprRef, Stmt};

/// Drops trailing script-end statements at the top level.
/// The legacy pipeline order (final passes inside
/// `translate`, then the `toGraphTargetItems` trailing
/// `ReturnVoid` trim) net-removes a trailing
/// `[ReturnVoid, ScriptEndItem]` pair; at the IR boundary
/// the trim has already removed the return, exposing the
/// script-end, which would otherwise print a stray
/// `return;`.
pub fn drop_trailing_script_ends(stmts: &mut Vec<Stmt>) {
    while matches!(stmts.last(), Some(Stmt::ScriptEnd(_))) {
        stmts.pop();
    }
}

/// Drops trailing void returns at the top level (paired
/// with `drop_trailing_script_ends`): the legacy
/// `toGraphTargetItems` trim removes a trailing
/// `ReturnVoid` only after the final passes made it
/// trailing (pass-deleted pushes/pops after it exposed
/// it); at the IR boundary the trim ran first, so a
/// pass-exposed trailing void return is dropped here.
pub fn drop_trailing_void_returns(stmts: &mut Vec<Stmt>) {
    while matches!(stmts.last(), Some(Stmt::Return(None))) {
        stmts.pop();
    }
}

/// Removes commands after unconditional transfers,
/// retaining label entries (Java `removeUnreachableCommands`,
/// `Graph.java:1579`).
pub fn remove_unreachable_commands(stmts: &mut Vec<Stmt>, dialect: Dialect) {
    let mut terminated = false;
    let mut i = 0;
    while i < stmts.len() {
        if terminated && !has_label_entry(&stmts[i]) {
            stmts.remove(i);
            continue;
        }
        for sub in stmts[i].subs_mut() {
            remove_unreachable_commands(sub, dialect);
        }
        terminated = is_unconditional_transfer(&stmts[i], dialect);
        i += 1;
    }
}

/// Whether the statement subtree has a label entry (Java
/// `hasLabelEntry`, `Graph.java:1544`).
fn has_label_entry(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Label(_)
        | Stmt::Goto {
            label: Some(_),
            body: Some(_),
        } => return true,
        _ => {}
    }
    stmt.subs()
        .iter()
        .any(|sub| sub.iter().any(has_label_entry))
}

/// Whether the statement unconditionally transfers control
/// (Java `isUnconditionalTransfer`, `Graph.java:1561`).
pub(crate) fn is_unconditional_transfer(stmt: &Stmt, dialect: Dialect) -> bool {
    match stmt {
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::ScriptEnd(_) => true,
        // Port `is_exit_item` registers the AVM2 return/throw
        // items only (see module doc).
        Stmt::Return(_) | Stmt::Throw(_) => dialect == Dialect::As3,
        // Statement-level `InvalidAvm2Item` converts to
        // captured text (exit item upstream).
        Stmt::Text(text, _) => text.starts_with("§§invalid("),
        Stmt::Expr(expr) => matches!(
            &expr.kind,
            ExprKind::Opaque {
                name,
                ..
            } if name.as_ref() == "InvalidAvm2Item"
        ),
        Stmt::Goto { body, .. } => match body {
            None => true,
            Some(body) => {
                !body.is_empty()
                    && body
                        .last()
                        .is_some_and(|last| is_unconditional_transfer(last, dialect))
            }
        },
        Stmt::If { then_, els, .. } => {
            !then_.is_empty()
                && !els.is_empty()
                && then_
                    .last()
                    .is_some_and(|last| is_unconditional_transfer(last, dialect))
                && els
                    .last()
                    .is_some_and(|last| is_unconditional_transfer(last, dialect))
        }
        _ => false,
    }
}

/// Removes top-level orphan set-temporaries left behind
/// when trait promotion moved their only readers into
/// trait-slot-const values (script/class initializer
/// bodies only; the legacy pipeline never recounts after
/// promotion, and its promotion step consumes the
/// declaring statement with the trait value). A temp
/// counts as read when a temp expression (incl. inside
/// `Local` computed chains) or a surviving converter
/// dup-read node (wrapper or its inner value, outside
/// trait-slot-const values and temp statements) remains.
/// Empty-value declaration copies stay (master prints
/// them for nested temps in regular bodies).
pub fn remove_promoted_orphan_temporaries<S: std::hash::BuildHasher>(
    stmts: &mut Vec<Stmt>,
    dup_reads: &[(i32, ExprRef)],
    pre_visible_reads: &HashSet<i32, S>,
) {
    let mut read = super::temp_reads::collect_temp_reads_list_incl_local_computed(stmts);
    if !dup_reads.is_empty() {
        let mut ptrs: HashSet<usize> = HashSet::new();
        super::temp_reads::collect_expr_ptrs_stmts(stmts, &mut ptrs);
        for (index, node) in dup_reads {
            if super::temp_reads::dup_node_survives(node, &ptrs) {
                read.insert(*index);
            }
        }
    }
    let mut side_effect_memo = crate::graph::fast_hasher::fast_hash_map();
    let mut idx = stmts.len();
    while idx > 0 {
        idx -= 1;
        let removed = match &stmts[idx] {
            Stmt::TempDecl { index, value, .. } => {
                !matches!(value.kind, ExprKind::Empty)
                    && !pre_visible_reads.contains(index)
                    && !read.contains(index)
                    && !has_side_effect_memo(value, &mut side_effect_memo)
            }
            _ => false,
        };
        if removed {
            stmts.remove(idx);
        }
    }
}

/// Removes side-effect-free unread set-temporaries (Java
/// `removeUnreadSetTemporaries`, `Graph.java:1730`).
pub fn remove_unread_set_temporaries(stmts: &mut Vec<Stmt>) {
    let read = collect_temp_reads_list(stmts);
    let mut side_effect_memo = crate::graph::fast_hasher::fast_hash_map();
    remove_unread_with_read(stmts, &read, &mut side_effect_memo);
}

/// Removes unread side-effect-free direct set-temporary
/// expressions from a loop condition/init/step list.
fn remove_unread_from_cond_list(
    exprs: &mut Vec<ExprRef>,
    read: &HashSet<i32>,
    side_effect_memo: &mut std::collections::HashMap<
        usize,
        bool,
        crate::graph::fast_hasher::FastBuildHasher,
    >,
) {
    let mut idx = exprs.len();
    while idx > 0 {
        idx -= 1;
        let removed = match &exprs[idx].kind {
            ExprKind::Temp {
                index,
                set: true,
                value: Some(value),
                ..
            } => !read.contains(index) && !has_side_effect_memo(value, side_effect_memo),
            _ => false,
        };
        if removed {
            exprs.remove(idx);
        }
    }
}

fn remove_unread_with_read(
    stmts: &mut Vec<Stmt>,
    read: &HashSet<i32>,
    side_effect_memo: &mut crate::graph::fast_hasher::FastHashMap<usize, bool>,
) {
    let mut idx = stmts.len();
    while idx > 0 {
        idx -= 1;
        // Java checks the read set first and short-circuits;
        // evaluating side effects for every temp
        // unconditionally is exponential over dup-shared
        // subtrees (FLEX-250 note in the legacy port).
        let removed = match &stmts[idx] {
            Stmt::TempAssign {
                index,
                value: Some(value),
            }
            | Stmt::TempDecl { index, value, .. } => {
                !read.contains(index) && !has_side_effect_memo(value, side_effect_memo)
            }
            _ => false,
        };
        if removed {
            stmts.remove(idx);
            continue;
        }
        // Loop condition/init/step lists are legacy
        // sublists: unread direct set-temporaries there
        // are removed too (see handle cond-list note).
        match &mut stmts[idx] {
            Stmt::While { cond, .. }
            | Stmt::UniversalLoop { cond, .. }
            | Stmt::DoWhile { cond, .. } => {
                remove_unread_from_cond_list(cond, read, side_effect_memo);
            }
            Stmt::For { init, step, .. } => {
                remove_unread_from_cond_list(init, read, side_effect_memo);
                remove_unread_from_cond_list(step, read, side_effect_memo);
            }
            _ => {}
        }
        for sub in stmts[idx].subs_mut() {
            remove_unread_with_read(sub, read, side_effect_memo);
        }
    }
}

/// Marks top-level temp assignments as declarations and
/// inserts declaration copies for nested ones (Java
/// `handleSetTemporaryDeclarations`, `Graph.java:1873`;
/// inserted copies carry the placeholder empty value like
/// the Java `null`-value copies). Returns the indices
/// marked at statement level (aliased set-temporary
/// expressions with the same index print the declaration
/// form via the print context's marked set).
pub fn handle_set_temporary_declarations(stmts: &mut Vec<Stmt>, dialect: Dialect) -> HashSet<i32> {
    let mut marked = HashSet::new();
    handle_set_temporary_declarations_inner(stmts, dialect, &mut marked);
    marked
}

fn handle_set_temporary_declarations_inner(
    stmts: &mut Vec<Stmt>,
    dialect: Dialect,
    marked: &mut HashSet<i32>,
) {
    let mut i = 0;
    while i < stmts.len() {
        if let Stmt::TempAssign {
            index,
            value: Some(value),
        } = &stmts[i]
        {
            let (index, value) = (*index, value.clone());
            marked.insert(index);
            let value = unwrap_temp_chain(&value, index);
            stmts[i] = Stmt::TempDecl {
                index,
                header: temp_decl_header(dialect, index),
                value,
            };
        }
        let nested = collect_nested_temps(&stmts[i], dialect);
        let mut insert_at = i;
        for index in nested {
            stmts.insert(
                insert_at,
                Stmt::TempDecl {
                    index,
                    header: temp_decl_header(dialect, index),
                    value: Expr::new(ExprKind::Empty),
                },
            );
            insert_at += 1;
        }
        i = insert_at;
        // Legacy `Block.getSubs` treats loop condition
        // lists as sublists (`WhileItem`/`DoWhileItem`
        // expression, `ForItem` first/final commands):
        // direct set-temporary items there are marked,
        // and nested ones get declaration copies inserted
        // in the list.
        match &mut stmts[i] {
            Stmt::While { cond, .. }
            | Stmt::UniversalLoop { cond, .. }
            | Stmt::DoWhile { cond, .. } => {
                handle_cond_list(cond, dialect, marked);
            }
            Stmt::For { init, step, .. } => {
                handle_cond_list(init, dialect, marked);
                handle_cond_list(step, dialect, marked);
            }
            _ => {}
        }
        for sub in stmts[i].subs_mut() {
            handle_set_temporary_declarations_inner(sub, dialect, marked);
        }
        i += 1;
    }
}

/// Handle-pass processing of one loop condition/init/step
/// expression list (legacy sublist semantics, see above).
fn handle_cond_list(exprs: &mut Vec<ExprRef>, dialect: Dialect, marked: &mut HashSet<i32>) {
    let mut i = 0;
    while i < exprs.len() {
        if let ExprKind::Temp {
            index, set: true, ..
        } = &exprs[i].kind
        {
            marked.insert(*index);
        }
        let nested = collect_nested_temps_in_expr(&exprs[i], dialect);
        let mut insert_at = i;
        for index in nested {
            exprs.insert(
                insert_at,
                Expr::new(ExprKind::Temp {
                    index,
                    value: Some(Expr::new(ExprKind::Empty)),
                    dup_src: false,
                    dup: false,
                    set: true,
                    declaration: true,
                }),
            );
            insert_at += 1;
        }
        i = insert_at + 1;
    }
}

/// Unwraps the temp chain with the same index (Java
/// `HasTempIndex` value chain in `SetTemporaryItem`
/// printing / declaration conversion).
fn unwrap_temp_chain(expr: &ExprRef, index: i32) -> ExprRef {
    let mut cur = expr.clone();
    loop {
        let next = match &cur.kind {
            ExprKind::Temp {
                index: idx,
                value: Some(inner),
                ..
            } if *idx == index => Some(inner.clone()),
            _ => None,
        };
        match next {
            Some(inner) => cur = inner,
            None => break,
        }
    }
    cur
}
