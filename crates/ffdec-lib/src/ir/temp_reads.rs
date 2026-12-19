// SPDX-License-Identifier: LGPL-3.0-or-later
//! Temp-read collection for the final passes (split of
//! `traverse.rs` for the layout gate): Java
//! `collectTempReads` (`Graph.java` collectTempReads,
//! ported in `graph/graph/merge_conditionals.rs`):
//! every `HasTempIndex` item except `SetTemporaryItem`
//! itself counts as a read, with the AVM2
//! `getPrintedChildren` compound-assignment rule
//! applied. Nested set-temporary collection lives in
//! [`super::temp_walk`].

use std::collections::HashSet;
use std::rc::Rc;

use super::{ExprKind, ExprRef, Stmt};

/// Collects temp indices read anywhere in a statement list
/// (Java `collectTempReads` over the top list).
#[must_use]
pub fn collect_temp_reads_list(stmts: &[Stmt]) -> HashSet<i32> {
    collect_temp_reads_impl(stmts, false, true, None)
}

/// Like [`collect_temp_reads_list`] but skips matching
/// expression nodes entirely (no count, no descent;
/// Java `collectTempReads` with the legacy port's
/// pattern exclusion for conditional merging).
#[must_use]
pub fn collect_temp_reads_list_filtered(
    stmts: &[Stmt],
    skip: &dyn Fn(&ExprRef) -> bool,
) -> HashSet<i32> {
    collect_temp_reads_impl(stmts, false, true, Some(skip))
}

/// Like [`collect_temp_reads_list`] but without the
/// captured-text arms (no `Text`/`CapturedDecl`/`Decl`/
/// `Opaque` scanning): only structural temp-expression
/// reads count. Used at the conversion boundary to
/// record which temps legacy `collectTempReads` could
/// see as real expression reads before promotion moves
/// readers into trait-slot-const values.
#[must_use]
pub fn collect_temp_reads_list_visible(stmts: &[Stmt]) -> HashSet<i32> {
    collect_temp_reads_impl(stmts, false, false, None)
}

fn collect_temp_reads_impl(
    stmts: &[Stmt],
    incl_local_computed: bool,
    incl_captured_text: bool,
    skip: Option<&dyn Fn(&ExprRef) -> bool>,
) -> HashSet<i32> {
    let mut read = HashSet::new();
    let mut visited = HashSet::new();
    for stmt in stmts {
        collect_temp_reads_stmt(
            stmt,
            &mut read,
            &mut visited,
            incl_local_computed,
            incl_captured_text,
            skip,
        );
    }
    read
}

/// Like [`collect_temp_reads_list`], but also walks `Local`
/// computed chains. IR `Local.computed` carries the legacy
/// `LocalRegAVM2Item.computedValue` (the value last assigned
/// to the register, often a dup-temp read); the legacy
/// recount never happens post-inject, so the IR post-inject
/// sweep must count those reads to match master's
/// pre-inject read set (inject folds direct dup readers
/// into getlocal `Local` reads).
#[must_use]
pub fn collect_temp_reads_list_incl_local_computed(stmts: &[Stmt]) -> HashSet<i32> {
    collect_temp_reads_impl(stmts, true, true, None)
}

fn collect_temp_reads_stmt(
    stmt: &Stmt,
    read: &mut HashSet<i32>,
    visited: &mut HashSet<usize>,
    incl_local_computed: bool,
    incl_captured_text: bool,
    skip: Option<&dyn Fn(&ExprRef) -> bool>,
) {
    // AVM2 `getPrintedChildren`: a compound set-local walks
    // object + compound value only (the object is a bare
    // local register, no temp reads).
    if let Stmt::AssignLocal {
        compound_value: Some(compound),
        ..
    } = stmt
    {
        collect_temp_reads_expr(
            compound,
            read,
            visited,
            incl_local_computed,
            incl_captured_text,
            skip,
        );
        return;
    }
    match stmt {
        // Captured-text statements (declaration items and
        // opaque statement captures) lose their subtree at
        // conversion; temp references in the rendered text
        // count as reads (conservative superset of the
        // legacy `visitChildren` walk over those subtrees).
        Stmt::Text(text, _) => {
            if incl_captured_text {
                scan_temp_refs(text, read);
            }
        }
        Stmt::CapturedDecl { reads, .. } => {
            if incl_captured_text {
                read.extend(reads.iter().copied());
            }
        }
        // Declaration tokens lose their assigned-value
        // subtree at conversion (same captured-text rule).
        Stmt::Decl(tokens) => {
            if incl_captured_text {
                scan_temp_refs(&super::tokens::tokens_to_string(tokens), read);
            }
        }
        // `SetTemporaryItem` itself is not a read; its value
        // subtree is walked (a dup chain to the same index
        // still counts, as upstream).
        Stmt::TempDecl { value, .. } => {
            collect_temp_reads_expr(
                value,
                read,
                visited,
                incl_local_computed,
                incl_captured_text,
                skip,
            );
        }
        Stmt::TempAssign { value, .. } => {
            if let Some(v) = value {
                collect_temp_reads_expr(
                    v,
                    read,
                    visited,
                    incl_local_computed,
                    incl_captured_text,
                    skip,
                );
            }
        }
        _ => {
            for expr in stmt.direct_exprs() {
                collect_temp_reads_expr(
                    &expr,
                    read,
                    visited,
                    incl_local_computed,
                    incl_captured_text,
                    skip,
                );
            }
        }
    }
    for sub in stmt.subs() {
        for child in sub {
            collect_temp_reads_stmt(
                child,
                read,
                visited,
                incl_local_computed,
                incl_captured_text,
                skip,
            );
        }
    }
}

fn collect_temp_reads_expr(
    expr: &ExprRef,
    read: &mut HashSet<i32>,
    visited: &mut HashSet<usize>,
    incl_local_computed: bool,
    incl_captured_text: bool,
    skip: Option<&dyn Fn(&ExprRef) -> bool>,
) {
    // Pattern exclusion (conditional merging): skip
    // entirely, mirroring the legacy walk order.
    if skip.is_some_and(|skip| skip(expr)) {
        return;
    }
    // Java `collectTempReads` identity-visited set: shared
    // dup-subtree `Rc`s walk once (else exponential).
    if !visited.insert(Rc::as_ptr(expr).cast::<()>() as usize) {
        return;
    }
    match &expr.kind {
        // Plain temp references count as reads;
        // set-temporary expressions do not (their own
        // index is a definition, as upstream), but their
        // value subtree is still walked below.
        ExprKind::Temp {
            index, set: false, ..
        } => {
            read.insert(*index);
        }
        // Opaque captures lose their subtree (see the
        // `Text` arm in `collect_temp_reads_stmt`).
        ExprKind::Opaque { rendered, .. } => {
            if incl_captured_text {
                scan_temp_refs(rendered, read);
            }
        }
        // `LocalRegAvm2Item` has no `visitChildren` override:
        // the default walks only the base value, never the
        // `computedValue` chain the IR `Local` carries. The
        // post-inject variant walks it (see
        // `collect_temp_reads_list_incl_local_computed`).
        ExprKind::Local { computed, .. } => {
            if incl_local_computed && let Some(c) = computed {
                collect_temp_reads_expr(
                    c,
                    read,
                    visited,
                    incl_local_computed,
                    incl_captured_text,
                    skip,
                );
            }
            return;
        }
        ExprKind::AssignLocal {
            compound_value: Some(compound),
            ..
        } => {
            collect_temp_reads_expr(
                compound,
                read,
                visited,
                incl_local_computed,
                incl_captured_text,
                skip,
            );
            return;
        }
        ExprKind::As2Function { body, .. } => {
            for stmt in body {
                collect_temp_reads_stmt(
                    stmt,
                    read,
                    visited,
                    incl_local_computed,
                    incl_captured_text,
                    skip,
                );
            }
            return;
        }
        _ => {}
    }
    for child in super::query::children(expr) {
        collect_temp_reads_expr(
            &child,
            read,
            visited,
            incl_local_computed,
            incl_captured_text,
            skip,
        );
    }
}

/// Inserts every `_temp_<index>` reference found in
/// captured text into the read set (see the `Text` arm in
/// `collect_temp_reads_stmt`).
fn scan_temp_refs(text: &str, read: &mut HashSet<i32>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        if bytes[i..].starts_with(b"_temp_") {
            let mut j = i + 6;
            let negative = j < bytes.len() && bytes[j] == b'-';
            if negative {
                j += 1;
            }
            let start = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > start
                && let Ok(mut n) = text[start..j].parse::<i32>()
            {
                if negative {
                    n = -n;
                }
                read.insert(n);
            }
            i = j.max(i + 6);
        } else {
            i += 1;
        }
    }
}

/// Collects expression `Rc` pointers in a statement list,
/// skipping trait-slot-const values and temp statements
/// (their readers do not keep a promoted orphan alive).
pub(super) fn collect_expr_ptrs_stmts(stmts: &[Stmt], out: &mut HashSet<usize>) {
    for stmt in stmts {
        if matches!(
            stmt,
            Stmt::TraitSlotConst { .. } | Stmt::TempDecl { .. } | Stmt::TempAssign { .. }
        ) {
            continue;
        }
        for expr in stmt.direct_exprs() {
            collect_expr_ptrs(&expr, out);
        }
        for sub in stmt.subs() {
            collect_expr_ptrs_stmts(sub, out);
        }
    }
}

fn collect_expr_ptrs(expr: &ExprRef, out: &mut HashSet<usize>) {
    let key = Rc::as_ptr(expr).cast::<()>() as usize;
    if !out.insert(key) {
        return;
    }
    for child in super::query::children(expr) {
        collect_expr_ptrs(&child, out);
    }
}

/// Whether a recorded dup node (or its unwrapped temp
/// value, when readers were stripped to the bare value)
/// survives in the collected pointer set.
pub(super) fn dup_node_survives(node: &ExprRef, ptrs: &HashSet<usize>) -> bool {
    let mut cur = node;
    loop {
        if ptrs.contains(&(Rc::as_ptr(cur).cast::<()>() as usize)) {
            return true;
        }
        match &cur.kind {
            ExprKind::Temp {
                value: Some(inner), ..
            } => cur = inner,
            _ => return false,
        }
    }
}
