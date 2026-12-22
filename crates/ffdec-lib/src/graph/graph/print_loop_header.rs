// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-header setup of `printGraph` (split of
//! `print_graph.rs` for the layout limit).

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_stack_ref::StackRef;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::SourceId;
use crate::graph::stop_part_kind::StopPartKind;
use crate::ir::print_arena::{StmtList, sl_push, stmt_list_new};

use super::print_graph_tail::loop_precontinue_walk;
use super::print_loop_boundary::{EntryChecksArgs, EntryOutcome, entry_checks};
use crate::ir::{Expr, ExprKind, Lit, Stmt};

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
    *current_ret = stmt_list_new();
    state.li = state.loop_item.clone();
    LoopHeaderOutcome::Header
}

/// Arguments for [`loop_entry`].
pub(crate) struct LoopEntryArgs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub state: &'a mut PrintState,
    pub ret_local: &'a StmtList,
    pub current_ret: &'a mut StmtList,
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
    pub local_line_start: Option<SourceId>,
    pub recursion_level: i32,
}

/// Outcome of [`loop_entry`].
pub(crate) enum LoopEntryOutcome {
    Header,
    Continue,
}

/// Iteration entry: command-list aliasing, loop
/// header setup, and precontinue walk.
pub(crate) fn loop_entry(args: LoopEntryArgs, stack_ref: &mut StackRef) -> LoopEntryOutcome {
    let LoopEntryArgs {
        graph,
        cx,
        state,
        ret_local,
        current_ret,
        stop_part,
        stop_part_kind,
        local_line_start,
        recursion_level,
    } = args;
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

/// Arguments for [`iteration_entry`].
pub(crate) struct IterationEntryArgs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub state: &'a mut PrintState,
    pub ret_local: &'a StmtList,
    pub current_ret: &'a mut StmtList,
    pub parent: Option<&'a GraphPartRef>,
    pub part_in_loop: &'a Option<GraphPartRef>,
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
    pub code: &'a std::rc::Rc<dyn GraphSource>,
    pub recursion_level: i32,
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
    args: IterationEntryArgs,
    stack_ref: &mut StackRef,
) -> IterationEntryOutcome {
    let IterationEntryArgs {
        graph,
        cx,
        state,
        ret_local,
        current_ret,
        parent,
        part_in_loop,
        stop_part,
        stop_part_kind,
        code,
        recursion_level,
    } = args;
    let EntryOutcome::Proceed {
        part,
        local_line_start,
    } = entry_checks(EntryChecksArgs {
        graph,
        cx,
        state,
        stack: stack_ref.as_mut(),
        ret_local,
        parent,
        part_in_loop,
        stop_part,
        stop_part_kind,
        code,
    })
    else {
        return IterationEntryOutcome::Break;
    };
    let LoopEntryOutcome::Header = loop_entry(
        LoopEntryArgs {
            graph,
            cx,
            state,
            ret_local,
            current_ret,
            stop_part,
            stop_part_kind,
            local_line_start,
            recursion_level,
        },
        stack_ref,
    ) else {
        return IterationEntryOutcome::Continue;
    };
    IterationEntryOutcome::Proceed(part)
}
