// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 `finalProcess` on the IR (AS2
//! boundary): port of Java `ActionGraph.finalProcess`
//! orchestration (function hoisting, tell-target
//! restructuring, frame-loaded resolution,
//! duplicated-comparison chains, for-in structuring,
//! enumerated-value removal, base segment, unreachable
//! goto cleanup) ending with the after-hook
//! (`finalProcessAfter`: base-after, for-in again,
//! label cleanup). Runs at the AS2 conversion
//! boundary when the in-translate legacy
//! `finalProcessAll` was skipped and the captured
//! final-process data is present.

pub mod chains;
pub mod deep;
pub mod forin;
pub mod forin_key;
pub mod forin_set;
pub mod frame;
pub mod tell;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::final_process_local_data::FinalProcessLocalData;

use crate::ir::final_process::base_final_process;
use crate::ir::final_process::cond_tails::check::is_block_stmt;
use crate::ir::{ExprKind, ExprRef, Stmt};

/// Context threaded through the AS2 final-process
/// segments (captured data + boundary services).
pub struct As2FinalCtx<'a, S = std::hash::RandomState> {
    /// SWF version (frame-loaded boolean semantics).
    pub version: i32,
    /// Loop count from captured data (new-loop id
    /// source for for-in structuring, as legacy).
    pub loops_len: i64,
    /// Max temp index counter (frame-loaded flags).
    pub max_temp: i32,
    /// Reserved flag names (scope strings + allocated).
    pub reserved_names: HashSet<String>,
    /// Labels of removed gotos (after-hook cleanup).
    pub labels_removed: HashSet<String>,
    /// Register reads by store address (copied-key
    /// matching), from captured data.
    pub register_reads: &'a [(i64, Vec<(i64, i32)>)],
    /// Source addresses by converted-expr pointer.
    pub expr_addrs: &'a HashMap<usize, i32, S>,
    /// Source positions by converted-expr pointer.
    pub expr_positions: &'a HashMap<usize, i32, S>,
}

impl<'a, S: std::hash::BuildHasher> As2FinalCtx<'a, S> {
    /// Builds the context from captured final data.
    #[must_use]
    pub fn new(
        version: i32,
        data: &'a FinalProcessLocalData,
        expr_addrs: &'a HashMap<usize, i32, S>,
        expr_positions: &'a HashMap<usize, i32, S>,
    ) -> Self {
        Self {
            version,
            loops_len: i64::try_from(data.loops.len()).unwrap_or(i64::MAX),
            max_temp: data.as2_max_temp_index,
            reserved_names: data.as2_frame_loaded_reserved_names.clone(),
            labels_removed: HashSet::new(),
            register_reads: &data.as2_register_reads,
            expr_addrs,
            expr_positions,
        }
    }

    /// Next frame-loaded temp flag name (Java
    /// `allocateFrameLoadedFlag`).
    pub fn allocate_flag(&mut self) -> String {
        loop {
            self.max_temp += 1;
            let name = format!("_temp_{}", self.max_temp);
            if self.reserved_names.insert(name.clone()) {
                return name;
            }
        }
    }

    /// Recorded source address for an expression.
    #[must_use]
    pub fn expr_addr(&self, expr: &ExprRef) -> i32 {
        self.expr_addrs
            .get(&(Rc::as_ptr(expr).cast::<()>() as usize))
            .copied()
            .unwrap_or(-1)
    }

    /// Recorded source position for an expression.
    #[must_use]
    pub fn expr_pos(&self, expr: &ExprRef) -> i32 {
        self.expr_positions
            .get(&(Rc::as_ptr(expr).cast::<()>() as usize))
            .copied()
            .unwrap_or(-1)
    }

    /// Register reads for a store address.
    #[must_use]
    pub fn reads_for_store(&self, addr: i64) -> Option<&[(i64, i32)]> {
        self.register_reads
            .iter()
            .find(|(store_addr, _)| *store_addr == addr)
            .map(|(_, reads)| reads.as_slice())
    }
}

/// Whether an expression is the enumerated-value
/// marker call (Java `EnumeratedValueActionItem`).
#[must_use]
pub fn is_enumerated_expr(expr: &ExprRef) -> bool {
    match &expr.kind {
        ExprKind::Call { callee, args, .. } => {
            args.is_empty()
                && matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "§§enumeration")
        }
        _ => false,
    }
}

/// Whether a statement is an enumerated-value item
/// (Java item or push-wrapped).
#[must_use]
pub fn is_enumerated_stmt(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Push {
            value: Some(value), ..
        } => is_enumerated_expr(value),
        Stmt::Expr(e) => is_enumerated_expr(e),
        _ => false,
    }
}

/// Whether a statement is a function item (Java
/// `FunctionActionItem` list-item form).
#[must_use]
pub fn is_function_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::As2Function { .. }))
}

/// AVM2-style `finalProcessAll` walk for AS2
/// (Java `finalProcessAll` with the ActionGraph
/// overrides): per list, AS2 segments then base,
/// recurse subs, then AS2 after-hook.
pub fn final_process_all_as2(stmts: &mut Vec<Stmt>, ctx: &mut As2FinalCtx<'_>) {
    walk(stmts, 0, ctx);
}

/// Boundary entry (Java `Graph.finalProcessAll`
/// with the ActionGraph overrides; first-pass
/// bodies skip it, as legacy did).
pub fn run_boundary<S: std::hash::BuildHasher>(
    stmts: &mut Vec<Stmt>,
    captured: &FinalProcessLocalData,
    version: i32,
    expr_addrs: &HashMap<usize, i32, S>,
    expr_positions: &HashMap<usize, i32, S>,
) {
    if captured.do_not_process_ifs {
        return;
    }
    // The walk context is concrete over the default
    // hasher; re-key the harvested maps once here.
    let expr_addrs: HashMap<usize, i32> = expr_addrs.iter().map(|(k, v)| (*k, *v)).collect();
    let expr_positions: HashMap<usize, i32> =
        expr_positions.iter().map(|(k, v)| (*k, *v)).collect();
    let mut ctx = As2FinalCtx::new(version, captured, &expr_addrs, &expr_positions);
    final_process_all_as2(stmts, &mut ctx);
}

pub(super) fn walk(list: &mut Vec<Stmt>, level: i32, ctx: &mut As2FinalCtx<'_>) {
    if level == 0 {
        hoist_functions(list);
    }
    tell::tell_target_pass(list);
    frame::resolve_frame_loaded(list, ctx);
    chains::resolve_duplicated_comparison_chains(list);
    forin::structure_for_in_loops(list, ctx);
    enumerated_removal(list);
    base_final_process(list);
    unreachable_goto_cleanup(list, ctx);
    let mut block_indices: Vec<usize> = Vec::new();
    for (i, item) in list.iter().enumerate() {
        if is_block_stmt(item) || is_function_stmt(item) {
            block_indices.push(i);
        }
    }
    for idx in block_indices {
        if is_function_stmt(&list[idx]) {
            if let Stmt::Expr(e) = &mut list[idx] {
                let expr_mut = Rc::make_mut(e);
                if let ExprKind::As2Function { body, .. } = &mut expr_mut.kind {
                    walk(body, level + 1, ctx);
                }
            }
            continue;
        }
        match &mut list[idx] {
            Stmt::While { cond, body, .. }
            | Stmt::UniversalLoop { cond, body, .. }
            | Stmt::DoWhile { cond, body, .. } => {
                walk_exprs(cond);
                walk(body, level + 1, ctx);
            }
            Stmt::For {
                init, body, step, ..
            } => {
                walk_exprs(init);
                walk(body, level + 1, ctx);
                walk_exprs(step);
            }
            _ => {
                for sub in list[idx].subs_mut() {
                    walk(sub, level + 1, ctx);
                }
            }
        }
    }
    // Function/class bodies nested in expressions
    // (detector-built classes, assigned functions):
    // legacy Block-subs recursion reaches them via
    // class/function items; the IR walk reaches them
    // here for every non-function statement.
    for item in list.iter_mut() {
        if !is_function_stmt(item) {
            deep::walk_stmt_bodies(item, level, ctx);
        }
    }
    super::after::base_final_process_after(list, level);
    forin::structure_for_in_loops(list, ctx);
    label_cleanup(list, ctx);
}

/// Legacy `getSubs` expression lists (loop
/// conditions/init/step): only enumerated-value
/// removal can fire on bare expressions here.
fn walk_exprs(exprs: &mut Vec<ExprRef>) {
    exprs.retain(|e| !is_enumerated_expr(e));
}

/// Java level-0 segment: trailing function items are
/// hoisted to the front (script-end items skipped).
fn hoist_functions(list: &mut Vec<Stmt>) {
    let mut removed: Vec<Stmt> = Vec::new();
    let mut index = list.len();
    while index > 0 {
        index -= 1;
        if matches!(list[index], Stmt::ScriptEnd(_)) {
            continue;
        }
        if is_function_stmt(&list[index]) {
            removed.insert(0, list.remove(index));
        } else {
            break;
        }
    }
    for (offset, item) in removed.into_iter().enumerate() {
        list.insert(offset, item);
    }
}

/// Java enumerated-value removal segment.
fn enumerated_removal(list: &mut Vec<Stmt>) {
    let mut t = 0usize;
    while t < list.len() {
        if is_enumerated_stmt(&list[t]) {
            list.remove(t);
        } else {
            t += 1;
        }
    }
}

/// Java unreachable-goto cleanup (after the base
/// segment): gotos directly following break /
/// continue / exit items are removed and their
/// labels recorded for the after-hook cleanup.
fn unreachable_goto_cleanup(list: &mut Vec<Stmt>, ctx: &mut As2FinalCtx<'_>) {
    let mut i = 1usize;
    while i < list.len() {
        if is_terminal_stmt(&list[i - 1])
            && let Stmt::Goto { label, .. } = &list[i]
        {
            if let Some(label) = label {
                ctx.labels_removed.insert(label.to_string());
            }
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

/// Terminal control for goto cleanup (Java
/// break/continue items plus the port's exit-item
/// list over converted forms; AS2 returns are not
/// exit items in the port list).
fn is_terminal_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::ScriptEnd(_)
    ) || matches!(stmt, Stmt::Text(text, _) if text.starts_with("§§invalid("))
        || matches!(
            stmt,
            Stmt::Expr(e) if matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "InvalidAvm2Item")
        )
}

/// Java after-hook label cleanup: labels whose only
/// gotos were removed are dropped.
fn label_cleanup(list: &mut Vec<Stmt>, ctx: &mut As2FinalCtx<'_>) {
    let mut used_labels: HashSet<String> = HashSet::new();
    collect_used_labels(list, &mut used_labels);
    let mut index = list.len();
    while index > 0 {
        index -= 1;
        if let Stmt::Label(label) = &list[index]
            && ctx.labels_removed.contains(label.as_ref())
            && !used_labels.contains(label.as_ref())
        {
            list.remove(index);
        }
    }
}

fn collect_used_labels(list: &[Stmt], used: &mut HashSet<String>) {
    for item in list {
        if let Stmt::Goto {
            label: Some(label), ..
        } = item
        {
            used.insert(label.to_string());
        }
        for sub in item.subs() {
            collect_used_labels(sub, used);
        }
        if let Stmt::Expr(e) = item
            && let ExprKind::As2Function { body, .. } = &e.kind
        {
            collect_used_labels(body, used);
        }
    }
}
