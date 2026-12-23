// SPDX-License-Identifier: LGPL-3.0-or-later
//! `printGraph` of `Graph` (split of `Graph.java`): the graph
//! walk converting parts to target items, plus the `check` /
//! `checkPartOutput` / `checkPartWithOutput` hooks.
//!
//! Rust adaptations (documented): command lists alias through
//! shared `CmdList` cells (see `cmd_list.rs`); the connected
//! output is checked out of / restored into its cell around
//! stack operations (marks are lost on restore); `ret`
//! lists are always marked lists in Rust (Java distinguishes
//! plain lists in a few spots); the recursion-level guard
//! throws like Java's `TranslateException` (returning partial
//! output lets sibling branches re-descend exponentially on
//! over-deep bodies), and a
//! per-body work budgets (see `ARENA_COPY_BUDGET`)
//! bounds the owned-box clone/reachability storms Java's aliasing
//! never pays.
//!
//! Branch sections live in `print_branches.rs`, loop
//! finalization in `handle_loop.rs`, switch handling in
//! `handle_switch.rs`.

use crate::graph::GraphContext;
use std::rc::Rc;

use super::print_branch_finish::{
    PhaseTailInputs, PhaseTailOutputs, advance_print_cursor, finish_loops, reset_linear_window_for,
};
use super::print_loop_header::{
    IterationEntryInputs, IterationEntryOutcome, IterationEntryOutputs, iteration_entry,
};
use super::print_translate::{TranslateCheckInputs, TranslateOutcome, translate_and_check};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::target_base::reset_work_counters;
use crate::graph::graph_target_item::target_base::set_path_budget_limit;
use crate::graph::graph_target_item::target_base::{PRINT_DEPTH, check_print_budget};
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list};
use crate::graph::loops::loop_local_data::LoopLocalData;
use crate::graph::print::print_stack_ref::StackRef;
use crate::graph::print::print_state::{PrintCx, PrintState};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use crate::graph::loops::loop_precontinue::PrintBudgetGuard;
use crate::graph::print::print_inputs::PrintGraphInnerInputs;

/// One iteration's translate step: `Ok(parse_next)`
/// to proceed, `Err(restart_part)` to restart the
/// walk at the returned part.
fn translate_iteration(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack_ref: &mut StackRef<'_>,
    current_ret: &StmtList,
    last_translated_part: &mut Option<GraphPartRef>,
    inputs: &TranslateCheckInputs<'_>,
) -> Result<bool, GraphPartRef> {
    match translate_and_check(
        graph,
        cx,
        stack_ref.as_mut(),
        current_ret,
        last_translated_part,
        inputs,
    ) {
        TranslateOutcome::Restart(restart) => Err(restart),
        TranslateOutcome::Proceed(parse_next) => Ok(parse_next),
    }
}

/// Recursion-level budget check (Java
/// `Graph.java:4748` throw; panicking surfaces as
/// a typed per-body failure in the batch seams).
fn check_recursion_level(level: i32, all_parts_len: usize) {
    assert!(
        level <= i32::try_from(all_parts_len + 1).unwrap_or(i32::MAX),
        "printGraph max recursion level reached."
    );
}

pub(crate) fn print_graph_with_cx<'a>(
    graph: &'a mut GraphContext,
    cx: &'a mut PrintCx<'_>,
    stack_in: &'a mut TranslateStack,
    inputs: &PrintGraphInnerInputs,
) -> StmtList {
    let _budget_guard = PrintBudgetGuard;
    let mut session = print_session_setup(graph, cx, stack_in, inputs);
    // Java dereferences the code field throughout; a graph
    // without code (constructor allows it) yields the
    // accumulated output unchanged here.
    let Some(code) = session.code.clone() else {
        return session.original_ret;
    };

    let mut stack_ref = StackRef::Borrowed(session.stack_in);

    'loop_print_graph: loop {
        check_print_budget();
        // Java `Graph.java:4748`:
        // `throw new TranslateException("printGraph max recursion level reached.")`.
        // Panicking here surfaces as a typed
        // per-body failure in the batch seams
        // instead of aborting the process.
        check_recursion_level(session.recursion_level, session.cx.inputs.all_parts.len());
        let part = match iteration_entry(
            session.graph,
            session.cx,
            &mut session.state,
            &mut stack_ref,
            &IterationEntryInputs {
                ret_local: &session.ret_local,
                parent: session.parent.as_ref(),
                part_in_loop: &session.part_in_loop,
                code: &code,
                recursion_level: session.recursion_level,
            },
            &mut IterationEntryOutputs {
                current_ret: &mut session.current_ret,
                stop_part: &mut session.stop_part,
                stop_part_kind: &mut session.stop_part_kind,
            },
        ) {
            IterationEntryOutcome::Proceed(part) => part,
            IterationEntryOutcome::Break => break 'loop_print_graph,
            IterationEntryOutcome::Continue => continue 'loop_print_graph,
        };

        reset_linear_window_for(
            &session.state,
            session.parent.as_ref(),
            &part,
            &session.current_ret,
            &mut session.linear_output_start,
            &mut session.last_translated_part,
            &mut session.expression_stack_join,
        );

        let parse_next = match translate_iteration(
            session.graph,
            session.cx,
            &mut stack_ref,
            &session.current_ret,
            &mut session.last_translated_part,
            &TranslateCheckInputs {
                part: &part,
                parent: session.parent.as_ref(),
                stop_part: &session.stop_part,
                stop_part_kind: &session.stop_part_kind,
                code: &code,
                linear_output_start: session.linear_output_start,
                current_loop: session.state.current_loop.as_ref(),
                recursion_level: session.recursion_level,
            },
        ) {
            Ok(parse_next) => parse_next,
            Err(restart) => {
                session.part_in_loop = Some(restart);
                continue 'loop_print_graph;
            }
        };

        if let Some((next_parent, next_part, next_ret)) = advance_print_cursor(
            session.graph,
            session.cx,
            &mut session.state,
            stack_ref.as_mut(),
            &part,
            &PhaseTailInputs {
                recursion_level: session.recursion_level,
                parse_next,
            },
            &mut PhaseTailOutputs {
                stop_part: &mut session.stop_part,
                stop_part_kind: &mut session.stop_part_kind,
                current_ret: &mut session.current_ret,
                ret_local: &mut session.ret_local,
                expression_stack_join: &mut session.expression_stack_join,
                loop_stack: &mut session.loop_stack,
            },
        ) {
            session.parent = Some(next_parent);
            session.part_in_loop = Some(next_part);
            session.ret_local = next_ret;
            continue 'loop_print_graph;
        }
        break 'loop_print_graph;
    }

    finish_loops(
        session.graph,
        session.cx,
        &mut session.loop_stack,
        session.recursion_level,
    );
    session.original_ret
}

/// Session state seeded from
/// [`PrintGraphInnerInputs`] for one print walk.
/// `graph`/`cx`/`stack_in` pass through to the
/// loop; the rest is owned walk state.
struct PrintSession<'a, 'b> {
    graph: &'a mut GraphContext,
    cx: &'a mut PrintCx<'b>,
    stack_in: &'a mut TranslateStack,
    code: Option<Rc<dyn GraphSource>>,
    original_ret: StmtList,
    ret_local: StmtList,
    stop_part: Vec<GraphPartRef>,
    stop_part_kind: Vec<StopPartKind>,
    part_in_loop: Option<GraphPartRef>,
    parent: Option<GraphPartRef>,
    recursion_level: i32,
    loop_stack: Vec<LoopLocalData>,
    last_translated_part: Option<GraphPartRef>,
    expression_stack_join: Option<GraphPartRef>,
    linear_output_start: usize,
    state: PrintState,
    current_ret: StmtList,
}

/// Seeds the print session (depth counters, list
/// aliases, initial walk state).
fn print_session_setup<'a, 'b>(
    graph: &'a mut GraphContext,
    cx: &'a mut PrintCx<'b>,
    stack_in: &'a mut TranslateStack,
    inputs: &PrintGraphInnerInputs,
) -> PrintSession<'a, 'b> {
    let parent_in = inputs.parent_in.clone();
    let part_in = inputs.part_in.clone();
    let stop_part_in = inputs.stop_part_in.clone();
    let stop_part_kind_in = inputs.stop_part_kind_in.clone();
    let ret_in = inputs.ret_in.clone();
    let recursion_level = inputs.recursion_level;

    PRINT_DEPTH.with(|d| {
        if d.get() == 0 {
            reset_work_counters();
            set_path_budget_limit(cx.inputs.all_parts.len());
        }
        d.set(d.get() + 1);
    });
    let ret = ret_in.unwrap_or_else(empty_stmt_list);
    let code = graph.code.clone();
    PrintSession {
        graph,
        cx,
        stack_in,
        code,
        original_ret: ret.clone(),
        ret_local: ret,
        stop_part: stop_part_in.unwrap_or_default(),
        stop_part_kind: stop_part_kind_in.unwrap_or_default(),
        part_in_loop: part_in,
        parent: parent_in,
        recursion_level,
        loop_stack: Vec::new(),
        last_translated_part: None,
        expression_stack_join: None,
        linear_output_start: 0,
        state: PrintState::new(),
        // Assigned from ret_local at each iteration start
        // (before any read).
        current_ret: empty_stmt_list(),
    }
}
