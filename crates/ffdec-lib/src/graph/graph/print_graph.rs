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
//! throws like Java's `TranslateException` (//! returning partial output let sibling branches
//! re-descend exponentially on over-deep bodies), and a
//! per-body work budgets (see `ARENA_COPY_BUDGET`)
//! bounds the owned-box clone/reachability storms Java's aliasing
//! never pays.
//!
//! Branch sections live in `print_branches.rs`, loop
//! finalization in `handle_loop.rs`, switch handling in
//! `handle_switch.rs`.

use crate::graph::graph::GraphContext;
use std::rc::Rc;

use super::print_loop_header::{IterationEntryArgs, IterationEntryOutcome, iteration_entry};
use super::print_part_tail::{
    LinearResetArgs, PhaseTailInputs, PhaseTailOutputs, finish_loops, part_tail,
    reset_linear_window,
};
use super::print_translate::{TranslateCheckInputs, TranslateOutcome, translate_and_check};
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_stack_ref::StackRef;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::target_base::reset_work_counters;
use crate::graph::graph_target_item::target_base::set_path_budget_limit;
use crate::graph::graph_target_item::target_base::{PRINT_DEPTH, check_print_budget};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, stmt_list_new};

use super::print_graph_args::PrintGraphInnerArgs;
use super::print_graph_tail::PrintBudgetGuard;

/// Recursion-level budget check (Java
/// `Graph.java:4748` throw; panicking surfaces as
/// a typed per-body failure in the batch seams).
fn check_recursion_level(level: i32, all_parts_len: usize) {
    assert!(
        level <= i32::try_from(all_parts_len + 1).unwrap_or(i32::MAX),
        "printGraph max recursion level reached."
    );
}

pub(crate) fn print_graph_inner(args: PrintGraphInnerArgs) -> StmtList {
    let _budget_guard = PrintBudgetGuard;
    let mut session = print_session_setup(args);
    // Java dereferences the code field throughout; a graph
    // without code (constructor allows it) yields the
    // accumulated output unchanged here.
    let Some(code) = session.code.clone() else {
        return session.original_ret;
    };

    let mut loop_stack: Vec<LoopLocalData> = Vec::new();
    let mut last_translated_part: Option<GraphPartRef> = None;
    let mut expression_stack_join: Option<GraphPartRef> = None;
    let mut linear_output_start: usize = 0;

    let mut state = PrintState::new();
    // Assigned from ret_local at each iteration start
    // (before any read).
    let mut current_ret = stmt_list_new();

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
            IterationEntryArgs {
                graph: session.graph,
                cx: session.cx,
                state: &mut state,
                ret_local: &session.ret_local,
                current_ret: &mut current_ret,
                parent: session.parent.as_ref(),
                part_in_loop: &session.part_in_loop,
                stop_part: &mut session.stop_part,
                stop_part_kind: &mut session.stop_part_kind,
                code: &code,
                recursion_level: session.recursion_level,
            },
            &mut stack_ref,
        ) {
            IterationEntryOutcome::Proceed(part) => part,
            IterationEntryOutcome::Break => break 'loop_print_graph,
            IterationEntryOutcome::Continue => continue 'loop_print_graph,
        };

        reset_linear_window(&mut LinearResetArgs {
            is_loop: state.is_loop,
            parent: session.parent.as_ref(),
            part: &part,
            current_ret: &current_ret,
            linear_output_start: &mut linear_output_start,
            last_translated_part: &mut last_translated_part,
            expression_stack_join: &mut expression_stack_join,
        });

        let parse_next = match translate_and_check(
            session.graph,
            session.cx,
            stack_ref.as_mut(),
            &current_ret,
            &mut last_translated_part,
            &TranslateCheckInputs {
                part: &part,
                parent: session.parent.as_ref(),
                stop_part: &session.stop_part,
                stop_part_kind: &session.stop_part_kind,
                code: &code,
                linear_output_start,
                current_loop: state.current_loop.as_ref(),
                recursion_level: session.recursion_level,
            },
        ) {
            TranslateOutcome::Restart(restart) => {
                session.part_in_loop = Some(restart);
                continue 'loop_print_graph;
            }
            TranslateOutcome::Proceed(parse_next) => parse_next,
        };

        if let Some((next_parent, next_part, next_ret)) = part_tail(
            session.graph,
            session.cx,
            &mut state,
            stack_ref.as_mut(),
            &part,
            &PhaseTailInputs {
                recursion_level: session.recursion_level,
                parse_next,
            },
            &mut PhaseTailOutputs {
                stop_part: &mut session.stop_part,
                stop_part_kind: &mut session.stop_part_kind,
                current_ret: &mut current_ret,
                ret_local: &mut session.ret_local,
                expression_stack_join: &mut expression_stack_join,
                loop_stack: &mut loop_stack,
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
        &mut loop_stack,
        session.recursion_level,
    );
    session.original_ret
}

/// Session state seeded from
/// [`PrintGraphInnerArgs`] for one print walk.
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
}

/// Seeds the print session (depth counters, list
/// aliases, initial walk state).
fn print_session_setup<'a, 'b>(args: PrintGraphInnerArgs<'a, 'b>) -> PrintSession<'a, 'b> {
    let PrintGraphInnerArgs {
        graph,
        cx,
        stack_in,
        parent_in,
        part_in,
        stop_part_in,
        stop_part_kind_in,
        ret_in,
        recursion_level,
    } = args;
    PRINT_DEPTH.with(|d| {
        if d.get() == 0 {
            reset_work_counters();
            set_path_budget_limit(cx.inputs.all_parts.len());
        }
        d.set(d.get() + 1);
    });
    let ret = ret_in.unwrap_or_else(stmt_list_new);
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
    }
}
