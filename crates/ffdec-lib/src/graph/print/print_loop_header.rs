// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-header setup of `printGraph` (split of
//! `print_graph.rs` for the layout limit).

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list, sl_push};
use crate::graph::item_arena::SourceId;
use crate::graph::print::print_stack_ref::StackRef;
use crate::graph::print::print_state::{PrintCx, PrintState};
use crate::graph::stop_part_kind::StopPartKind;

use super::print_loop_boundary::{EntryChecksInputs, EntryOutcome, entry_checks};
use crate::graph::ir::{Expr, ExprKind, Lit, Stmt};
use crate::graph::loops::loop_precontinue::loop_precontinue_walk;

/// Outcome of the loop-header setup.
pub(crate) enum LoopHeaderOutcome {
    Header,
    Continue,
}

/// Loop-header setup: owned stack clone, loop
/// statement push, fresh command cell.
pub(crate) fn loop_header_stmt(
    state: &mut PrintState,
    stack_ref: &mut StackRef,
    ret_local: &StmtList,
    current_ret: &mut StmtList,
) -> LoopHeaderOutcome {
    *stack_ref = StackRef::Owned(Box::new(stack_ref.as_mut().clone()));
    // Java: clear the cloned stack except a
    // branch-stack-resistant top (no ported
    // implementors yet — see print_helpers note).
    stack_ref.as_mut().clear();
    let Some(loop_ref) = state.current_loop.clone() else {
        // is_loop without a current loop cannot happen
        // (set together above); skip item creation.
        return LoopHeaderOutcome::Continue;
    };
    let loop_stmt = Stmt::UniversalLoop {
        cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
        body: Vec::new(),
        label: None,
        loop_id: loop_ref.borrow().id,
        line: 0,
    };
    state.loop_item = Some(loop_stmt.clone());
    sl_push(ret_local, loop_stmt);
    // currentRet aliases loopItem.commands in Java;
    // here the loop item's commands are taken at
    // handleLoop time, so currentRet is a fresh
    // cell and loop_item receives its contents then.
    *current_ret = empty_stmt_list();
    state.li = state.loop_item.clone();
    LoopHeaderOutcome::Header
}

/// Read-only inputs of [`loop_entry`].
pub(crate) struct LoopEntryInputs<'a> {
    pub ret_local: &'a StmtList,
    pub local_line_start: Option<SourceId>,
    pub recursion_level: i32,
}

/// Mutable outputs of [`loop_entry`].
pub(crate) struct LoopEntryOutputs<'a> {
    pub current_ret: &'a mut StmtList,
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
}

/// Outcome of [`loop_entry`].
pub(crate) enum LoopEntryOutcome {
    Header,
    Continue,
}

/// Iteration entry: command-list aliasing, loop
/// header setup, and precontinue walk.
pub(crate) fn loop_entry(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack_ref: &mut StackRef<'_>,
    inputs: &LoopEntryInputs<'_>,
    outputs: &mut LoopEntryOutputs<'_>,
) -> LoopEntryOutcome {
    let ret_local = inputs.ret_local;
    let local_line_start = inputs.local_line_start;
    let recursion_level = inputs.recursion_level;
    let current_ret = &mut *outputs.current_ret;
    let stop_part = &mut *outputs.stop_part;
    let stop_part_kind = &mut *outputs.stop_part_kind;
    // Java aliases currentRet = ret here.
    *current_ret = ret_local.clone();
    state.s_pre_loop = Some(stack_ref.as_mut().clone());
    if !state.is_loop {
        return LoopEntryOutcome::Header;
    }
    if matches!(
        loop_header_stmt(state, stack_ref, ret_local, current_ret),
        LoopHeaderOutcome::Continue
    ) {
        return LoopEntryOutcome::Continue;
    }
    loop_precontinue_walk(
        graph,
        cx,
        state,
        stop_part,
        stop_part_kind,
        local_line_start,
        recursion_level,
    );
    LoopEntryOutcome::Header
}

/// Read-only inputs of [`iteration_entry`].
pub(crate) struct IterationEntryInputs<'a> {
    pub ret_local: &'a StmtList,
    pub parent: Option<&'a GraphPartRef>,
    pub part_in_loop: &'a Option<GraphPartRef>,
    pub code: &'a std::rc::Rc<dyn GraphSource>,
    pub recursion_level: i32,
}

/// Mutable outputs of [`iteration_entry`].
pub(crate) struct IterationEntryOutputs<'a> {
    pub current_ret: &'a mut StmtList,
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
}

/// Outcome of [`iteration_entry`].
pub(crate) enum IterationEntryOutcome {
    Break,
    Continue,
    Proceed(GraphPartRef),
}

/// Entry checks followed by loop-entry setup of
/// one iteration.
pub(crate) fn iteration_entry(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack_ref: &mut StackRef<'_>,
    inputs: &IterationEntryInputs<'_>,
    outputs: &mut IterationEntryOutputs<'_>,
) -> IterationEntryOutcome {
    let ret_local = inputs.ret_local;
    let parent = inputs.parent;
    let part_in_loop = inputs.part_in_loop;
    let code = inputs.code;
    let recursion_level = inputs.recursion_level;
    let current_ret = &mut *outputs.current_ret;
    let stop_part = &mut *outputs.stop_part;
    let stop_part_kind = &mut *outputs.stop_part_kind;
    let EntryOutcome::Proceed {
        part,
        local_line_start,
    } = entry_checks(
        graph,
        cx,
        state,
        stack_ref.as_mut(),
        &EntryChecksInputs {
            ret_local,
            parent,
            part_in_loop,
            stop_part,
            stop_part_kind,
            code,
        },
    )
    else {
        return IterationEntryOutcome::Break;
    };
    let LoopEntryOutcome::Header = loop_entry(
        graph,
        cx,
        state,
        stack_ref,
        &LoopEntryInputs {
            ret_local,
            local_line_start,
            recursion_level,
        },
        &mut LoopEntryOutputs {
            current_ret,
            stop_part,
            stop_part_kind,
        },
    ) else {
        return IterationEntryOutcome::Continue;
    };
    IterationEntryOutcome::Proceed(part)
}
