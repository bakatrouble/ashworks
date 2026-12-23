// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR stack drain at the conversion boundary
//! (step 5a): Java `makeAllCommands` =
//! `TranslateStack.finishBlock(output, true)`
//! (Graph.java:6443-6445, TranslateStack.java:383)
//! over the captured leftover stack.

use std::collections::{HashMap, HashSet};

use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::translate_stack::StackSnapshot;
use crate::graph::translate_stack::output::is_branch_stack_resistant;

use super::convert::ConvertCtx;
use super::resolve_pops::is_exit_stmt;
use super::{ExprRef, Stmt};
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::unit_arena::ids_from_nodes;
use crate::graph::unit_arena::must_rc;

/// One leftover stack item converted for the drain,
/// with the legacy classifications `finishBlock`
/// branches on (Java `instanceof PopItem` /
/// `BranchStackResistant`).
pub struct StackItemIr {
    /// Converted stack value.
    pub expr: ExprRef,
    /// Java `p instanceof PopItem` (dropped).
    pub is_pop: bool,
    /// Java `p instanceof BranchStackResistant`
    /// (kept on the stack under `makeBranch`).
    pub branch_resistant: bool,
}

/// Boundary conversion of a [`StackSnapshot`]:
/// stack items become expressions (flags recorded
/// from the legacy items), the output queue becomes
/// statements.
pub struct ConvertedStack {
    /// Leftover stack items, bottom to top.
    pub items: Vec<StackItemIr>,
    /// Converted output-queue statements.
    pub queue: Vec<Stmt>,
    /// Gate/flag bits (see the `*_FLAG` consts).
    pub flags: u8,
}

impl ConvertedStack {
    pub const CONNECTED: u8 = 1 << 0;
    pub const DO_NO_PUSH: u8 = 1 << 1;
    pub const PRESERVE_ON_SCRIPT_END: u8 = 1 << 2;
    pub const QUEUE_LAST_DISCARDS: u8 = 1 << 3;

    /// Java `connectedOutput != null` gate.
    #[must_use]
    pub fn connected(&self) -> bool {
        self.flags & Self::CONNECTED != 0
    }

    /// Java `doNoPushItemsToOutput`.
    #[must_use]
    pub fn do_no_push(&self) -> bool {
        self.flags & Self::DO_NO_PUSH != 0
    }

    /// Java `preserveStackOnScriptEnd`.
    #[must_use]
    pub fn preserve_on_script_end(&self) -> bool {
        self.flags & Self::PRESERVE_ON_SCRIPT_END != 0
    }

    /// Java `discardsStack` of the queue tail.
    #[must_use]
    pub fn queue_last_discards(&self) -> bool {
        self.flags & Self::QUEUE_LAST_DISCARDS != 0
    }
}

/// Converts a legacy stack snapshot with the
/// boundary conversion context (shared memo with
/// the body conversion).
pub fn convert_snapshot(ctx: &mut ConvertCtx<'_>, snap: StackSnapshot) -> ConvertedStack {
    let queue_last_discards = snap.queue.last().is_some_and(|node| {
        let item = must_rc(node.id());
        is_exit_item(node.id())
            && !(snap.preserve_stack_on_script_end && item.as_item::<ScriptEndItem>().is_some())
    });
    let items = snap
        .items
        .iter()
        .map(|&item| {
            let item_rc = must_rc(item);
            StackItemIr {
                expr: super::convert::convert_expr(ctx, item),
                is_pop: item_rc.as_item::<PopItem>().is_some(),
                branch_resistant: is_branch_stack_resistant(item),
            }
        })
        .collect();
    let queue_ids = ids_from_nodes(snap.queue);
    let queue = super::convert::convert_body_ctx(ctx, &queue_ids);
    ConvertedStack {
        items,
        queue,
        flags: (if snap.connected {
            ConvertedStack::CONNECTED
        } else {
            0
        }) | (if snap.do_no_push_items_to_output {
            ConvertedStack::DO_NO_PUSH
        } else {
            0
        }) | (if snap.preserve_stack_on_script_end {
            ConvertedStack::PRESERVE_ON_SCRIPT_END
        } else {
            0
        }) | (if queue_last_discards {
            ConvertedStack::QUEUE_LAST_DISCARDS
        } else {
            0
        }),
    }
}

/// Converts an optional snapshot (boundaries
/// without a captured stack skip the drain,
/// matching the legacy early-return bodies).
pub fn convert_optional(
    ctx: &mut ConvertCtx<'_>,
    snap: Option<StackSnapshot>,
) -> Option<ConvertedStack> {
    snap.map(|snap| convert_snapshot(ctx, snap))
}

/// One-call boundary tail: convert the snapshot
/// with the boundary context, process ifs,
/// propagate breaks, drain the stack (Java order:
/// `processIfs`, `propagateBreaks`,
/// `makeAllCommands`). Takes (and drains) the
/// captured snapshot from the final-process data.
pub fn finish_boundary(
    ctx: &mut ConvertCtx<'_>,
    stmts: &mut Vec<Stmt>,
    data: &mut Option<FinalProcessLocalData>,
) {
    let skip = data.as_ref().is_some_and(|data| data.do_not_process_ifs);
    let labels = data
        .as_mut()
        .map_or_else(Vec::new, |data| std::mem::take(&mut data.goto_labels));
    let snap = data.as_mut().and_then(|data| data.stack_snapshot.take());
    finish_boundary_core(ctx, stmts, snap, skip, labels);
}

/// [`finish_boundary`] over borrowed captured
/// data (AS2 boundary clones the snapshot).
pub fn finish_boundary_ref(
    ctx: &mut ConvertCtx<'_>,
    stmts: &mut Vec<Stmt>,
    data: Option<&FinalProcessLocalData>,
) {
    let snap = data.and_then(|data| data.stack_snapshot.clone());
    let skip = data.is_some_and(|data| data.do_not_process_ifs);
    let labels = data.map_or_else(Vec::new, |data| data.goto_labels.clone());
    finish_boundary_core(ctx, stmts, snap, skip, labels);
}

/// Labels used exactly once among the remaining
/// print-phase goto records (Java single-use
/// un-naming set, counted after `processIfGotos`
/// merge removals).
fn single_use_labels(labels: &[Option<String>]) -> HashSet<String> {
    let mut counts: HashMap<String, i32> = HashMap::new();
    for label in labels.iter().flatten() {
        *counts.entry(label.clone()).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .filter_map(|(label, count)| (count == 1).then_some(label))
        .collect()
}

fn finish_boundary_core(
    ctx: &mut ConvertCtx<'_>,
    stmts: &mut Vec<Stmt>,
    snap: Option<StackSnapshot>,
    do_not_process_ifs: bool,
    mut goto_labels: Vec<Option<String>>,
) {
    let converted = convert_optional(ctx, snap);
    crate::ir::final_process::process_if_gotos_phase2::process_if_gotos2(stmts);
    crate::ir::final_process::process_if_gotos::process_if_gotos(&mut goto_labels, stmts);
    let single_use = single_use_labels(&goto_labels);
    super::goto_expand::null_single_use_labels(stmts, &single_use);
    super::goto_expand::expand_gotos(stmts);
    let root_snapshot = stmts.clone();
    super::merge_conditionals::merge_duplicated_conditionals(stmts, &root_snapshot);
    super::process_ifs::process_ifs(stmts, do_not_process_ifs);
    propagate_and_finish(stmts, converted);
}

/// Boundary tail: break propagation, then the
/// stack drain (Java `propagateBreaks` then
/// `makeAllCommands`).
pub fn propagate_and_finish(stmts: &mut Vec<Stmt>, converted: Option<ConvertedStack>) {
    super::propagate_breaks::propagate_breaks(stmts);
    if let Some(snap) = converted {
        finish_block_ir(stmts, snap);
    }
}

/// Java `finishBlock(output, true)` on the IR list
/// (`makeAllCommands`): splice leftover stack
/// values (as pushes, or bare at exit tails) at the
/// command tail, then append the output queue.
pub fn finish_block_ir(stmts: &mut Vec<Stmt>, snap: ConvertedStack) {
    if !snap.connected() {
        return;
    }
    if snap.do_no_push() {
        stmts.extend(snap.queue);
        return;
    }
    let mut clen = stmts.len();
    let mut is_exit = snap.queue_last_discards();
    if clen > 0 && matches!(stmts[clen - 1], Stmt::ScriptEnd(_)) {
        clen -= 1;
        is_exit |= !snap.preserve_on_script_end();
    }
    if clen > 0 && is_exit_stmt(&stmts[clen - 1]) {
        is_exit = true;
        clen -= 1;
    }
    if clen > 0 && matches!(stmts[clen - 1], Stmt::Break { .. }) {
        clen -= 1;
    }
    if clen > 0 && matches!(stmts[clen - 1], Stmt::Continue { .. }) {
        clen -= 1;
    }
    // Java inserts each item at `clen` walking the
    // stack top-down; collecting bottom-up and
    // splicing once yields the same order.
    let mut wrapped: Vec<Stmt> = Vec::new();
    for item in &snap.items {
        if item.branch_resistant || item.is_pop {
            continue;
        }
        wrapped.push(if is_exit {
            Stmt::Expr(item.expr.clone())
        } else {
            Stmt::Push {
                value: Some(item.expr.clone()),
                as_comment: false,
            }
        });
    }
    let tail: Vec<Stmt> = stmts.drain(clen..).collect();
    stmts.extend(wrapped);
    stmts.extend(tail);
    stmts.extend(snap.queue);
}
