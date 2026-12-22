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

use crate::graph::graph::hooks_dispatch::CheckArgs;
use crate::graph::graph::hooks_dispatch::CheckPartOutputArgs;
use crate::graph::graph::hooks_dispatch::CheckPartWithOutputArgs;
use crate::graph::graph::print_branches::HandlePartBranchesArgs;
use crate::graph::graph::print_loop_boundary::CheckLoopBoundariesArgs;
use crate::graph::graph::print_stop_visited::CheckStopAndVisitedArgs;
use crate::graph::graph::print_translate::TranslateIntoOutputArgs;
use std::rc::Rc;

use super::handle_loop::handle_loop;
use super::hooks::can_use_precontinue;
use super::hooks_dispatch::check;
use super::hooks_dispatch::check_part_output;
use super::hooks_dispatch::check_part_with_output;
use super::hooks_dispatch::get_next_parts;
use super::print_branches::handle_part_branches;
use super::print_graph_tail::snapshot_loop_data;
use super::print_graph_tail::walk_precontinue;
use super::print_loop_boundary::check_loop_boundaries;
use super::print_stmt_connected::make_all_commands_cmd;
use super::print_stmt_connected::stack_restore_connected_stmt;
use super::print_stmt_connected::stack_set_connected_stmt;
use super::print_stop_visited::check_stop_and_visited;
use super::print_translate::translate_into_output;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_stack_ref::StackRef;
use crate::graph::graph::print_state::PrintState;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::target_base::reset_work_counters;
use crate::graph::graph_target_item::target_base::set_path_budget_limit;
use crate::graph::graph_target_item::target_base::{PRINT_DEPTH, check_print_budget};
use crate::graph::stop_part_kind::StopPartKind;
use crate::ir::print_arena::{
    StmtList, sl_extend_plain, sl_len, sl_push, sl_snapshot, stmt_list_new,
};
use crate::ir::{Expr, ExprKind, Lit, Stmt};

use super::print_graph_args::PrintGraphInnerArgs;
use super::print_graph_tail::PrintBudgetGuard;

#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(crate) fn print_graph_inner(args: PrintGraphInnerArgs<'_, '_, '_, '_>) -> StmtList {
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
            set_path_budget_limit(cx.all_parts.len());
        }
        d.set(d.get() + 1);
    });
    let _budget_guard = PrintBudgetGuard;
    let ret = ret_in.unwrap_or_else(stmt_list_new);
    let original_ret = ret.clone();
    // Java dereferences the code field throughout; a graph
    // without code (constructor allows it) yields the
    // accumulated output unchanged here.
    let Some(code) = graph.code.clone() else {
        return original_ret;
    };

    let mut loop_stack: Vec<LoopLocalData> = Vec::new();
    let mut last_translated_part: Option<GraphPartRef> = None;
    let mut expression_stack_join: Option<GraphPartRef> = None;
    let mut linear_output_start: usize = 0;

    let mut state = PrintState::new();
    // Assigned from ret_local at each iteration start
    // (before any read).
    let mut current_ret: StmtList;
    let mut parent: Option<GraphPartRef> = parent_in;
    let mut part_in_loop: Option<GraphPartRef> = part_in;
    let mut stop_part: Vec<GraphPartRef> = stop_part_in.unwrap_or_default();
    let mut stop_part_kind: Vec<StopPartKind> = stop_part_kind_in.unwrap_or_default();
    let mut ret_local = ret;

    let mut stack_ref = StackRef::Borrowed(stack_in);

    'loop_print_graph: loop {
        check_print_budget();
        // Java `Graph.java:4748`:
        // `throw new TranslateException("printGraph max recursion level reached.")`.
        // Panicking here surfaces as a typed
        // per-body failure in the batch seams
        // instead of aborting the process.
        assert!(
            recursion_level <= i32::try_from(cx.all_parts.len() + 1).unwrap_or(i32::MAX),
            "printGraph max recursion level reached."
        );
        let Some(current_part) = part_in_loop.clone() else {
            break 'loop_print_graph;
        };
        let local_data_ref = cx.local_data;
        let all_parts_ref = cx.all_parts;
        let Some(checked) = check_part_with_output(CheckPartWithOutputArgs {
            graph,
            cx,
            output: &ret_local,
            stack: stack_ref.as_mut(),
            local_data: local_data_ref,
            prev: parent.as_ref(),
            part: &current_part,
            all_parts: all_parts_ref,
        }) else {
            break 'loop_print_graph;
        };
        let part = checked;
        state.precontinue_commands = stmt_list_new();

        let local_line_start = cx.local_data.borrow().line_start_instruction();
        let broke_out = check_loop_boundaries(CheckLoopBoundariesArgs {
            graph,
            cx,
            state: &mut state,
            stack: stack_ref.as_mut(),
            ret_local: &ret_local,
            part: &part,
            code: &code,
            local_line_start: local_line_start.as_ref(),
        });
        if broke_out {
            break 'loop_print_graph;
        }

        if check_stop_and_visited(CheckStopAndVisitedArgs {
            graph,
            cx,
            state: &mut state,
            stop_part: &stop_part,
            stop_part_kind: &stop_part_kind,
            ret_local: &ret_local,
            part: &part,
            code: &code,
            local_line_start: local_line_start.as_ref(),
            stack: stack_ref.as_mut(),
        }) {
            break 'loop_print_graph;
        }
        // Java aliases currentRet = ret here.
        current_ret = ret_local.clone();
        state.s_pre_loop = Some(stack_ref.as_mut().clone());
        if state.is_loop {
            stack_ref = StackRef::Owned(Box::new(stack_ref.as_mut().clone()));
            // Java: clear the cloned stack_ref.as_mut() except a
            // branch-stack_ref.as_mut()-resistant top (no ported
            // implementors yet — see print_helpers note).
            stack_ref.as_mut().clear();
            let Some(loop_ref) = state.current_loop.clone() else {
                // is_loop without a current loop cannot happen
                // (set together above); skip item creation.
                continue 'loop_print_graph;
            };
            let loop_stmt = Stmt::UniversalLoop {
                cond: vec![Expr::new(ExprKind::Lit(Lit::Bool(true)))],
                body: Vec::new(),
                label: None,
                loop_id: loop_ref.borrow().id,
                line: 0,
            };
            state.loop_item = Some(loop_stmt.clone());
            sl_push(&ret_local, loop_stmt);
            // currentRet aliases loopItem.commands in Java;
            // here the loop item's commands are taken at
            // handleLoop time, so currentRet is a fresh
            // cell and loop_item receives its contents then.
            current_ret = stmt_list_new();
            state.li = state.loop_item.clone();
            if state
                .current_loop
                .as_ref()
                .is_some_and(|current| current.borrow().loop_pre_continue.is_some())
                && !can_use_precontinue(
                    graph,
                    &*cx.local_data.borrow(),
                    crate::helpers::expect_some(state.current_loop.as_ref(), "checked"),
                )
            {
                crate::helpers::expect_some(state.current_loop.as_ref(), "checked")
                    .borrow_mut()
                    .loop_pre_continue = None;
            }
            if state
                .current_loop
                .as_ref()
                .is_some_and(|current| current.borrow().loop_pre_continue.is_some())
            {
                walk_precontinue(
                    graph,
                    cx,
                    &mut state,
                    &mut stop_part,
                    &mut stop_part_kind,
                    local_line_start,
                    recursion_level,
                );
            }
        }

        let mut parse_next = true;
        let continues_expression = !state.is_loop
            && expression_stack_join
                .as_ref()
                .is_some_and(|join| Rc::ptr_eq(join, &part));
        if !continues_expression
            && (state.is_loop
                || parent.is_none()
                || parent.as_ref().is_some_and(|p| {
                    last_translated_part
                        .as_ref()
                        .is_none_or(|last| !Rc::ptr_eq(p, last))
                })
                || parent.as_ref().is_some_and(|p| {
                    let borrowed = p.borrow();
                    borrowed.next_parts.len() != 1 || !Rc::ptr_eq(&borrowed.next_parts[0], &part)
                })
                || part.borrow().refs.len() != 1
                || !part.borrow().refs.first().is_some_and(|assigned| {
                    parent.as_ref().is_some_and(|p| Rc::ptr_eq(assigned, p))
                }))
        {
            linear_output_start = sl_len(&current_ret);
        }
        last_translated_part = None;
        expression_stack_join = None;
        {
            let mut borrowed = current_ret.borrow_mut();
            borrowed.clear_current_parts();
        }

        let output = stmt_list_new();
        current_ret.borrow().start_part(part.clone());
        {
            let marks = current_ret.borrow().current_parts().clone();
            let marks_snapshot: Vec<GraphPartRef> = marks.borrow().clone();
            output.borrow().start_parts(&marks_snapshot);
        }
        stack_set_connected_stmt(graph, stack_ref.as_mut(), &current_ret, 0);
        let stop = check_part_output(CheckPartOutputArgs {
            graph,
            cx,
            current_ret: &current_ret,
            stack: stack_ref.as_mut(),
            parent: parent.as_ref(),
            part: &part,
            stop_part: &stop_part,
            stop_part_kind: &stop_part_kind,
            current_loop: state.current_loop.as_ref(),
            recursion_level,
        });
        if stop {
            parse_next = false;
        } else if let Some(restart) = translate_into_output(TranslateIntoOutputArgs {
            graph,
            cx,
            stack: stack_ref.as_mut(),
            part: &part,
            current_ret: &current_ret,
            output: &output,
            code: &code,
            linear_output_start,
        }) {
            part_in_loop = Some(restart);
            continue 'loop_print_graph;
        }

        if parse_next {
            let ret_check = check(CheckArgs {
                graph,
                cx,
                current_ret: &current_ret,
                code: &code,
                stack: stack_ref.as_mut(),
                parent: parent.as_ref(),
                part: &part,
                stop_part: &stop_part,
                stop_part_kind: &stop_part_kind,
                output: &output,
                current_loop: state.current_loop.as_ref(),
            });
            if let Some(check_items) = ret_check {
                if !check_items.is_empty() {
                    sl_extend_plain(&current_ret, check_items);
                }
                parse_next = false;
            } else {
                let output_items = sl_snapshot(&output);
                sl_extend_plain(&current_ret, output_items);
                last_translated_part = Some(part.clone());
            }
        }

        if parse_next {
            stack_set_connected_stmt(graph, stack_ref.as_mut(), &current_ret, 0);
            handle_part_branches(HandlePartBranchesArgs {
                graph,
                cx,
                state: &mut state,
                stack: stack_ref.as_mut(),
                part: &part,
                parent: &parent,
                stop_part: &mut stop_part,
                stop_part_kind: &mut stop_part_kind,
                current_ret: &mut current_ret,
                ret_local: &mut ret_local,
                expression_stack_join: &mut expression_stack_join,
                recursion_level,
            });
            if state.next_one_part.is_none()
                && get_next_parts(graph, &*cx.local_data.borrow(), &part).len() == 1
            {
                state.next_one_part =
                    Some(get_next_parts(graph, &*cx.local_data.borrow(), &part)[0].clone());
            }
            if get_next_parts(graph, &*cx.local_data.borrow(), &part).is_empty() {
                make_all_commands_cmd(graph, cx, &current_ret, stack_ref.as_mut());
            }
            stack_restore_connected_stmt(graph, stack_ref.as_mut(), &current_ret);
        }

        if let Some(next_part) = state.next_one_part.take() {
            if state.is_loop {
                loop_stack.push(snapshot_loop_data(
                    &state,
                    &part,
                    &stop_part,
                    &stop_part_kind,
                    &ret_local,
                    &current_ret,
                ));
            }
            parent = Some(part.clone());
            part_in_loop = Some(next_part);
            state.reset_for_next_part();
            // Java rebinds ret = currentRet here (the
            // original list keeps the loop item; the body
            // accumulates in the commands list).
            ret_local = current_ret.clone();
            continue 'loop_print_graph;
        }

        if state.is_loop {
            loop_stack.push(snapshot_loop_data(
                &state,
                &part,
                &stop_part,
                &stop_part_kind,
                &ret_local,
                &current_ret,
            ));
        }
        break 'loop_print_graph;
    }

    while let Some(loop_data) = loop_stack.pop() {
        if loop_data.is_loop && loop_data.loop_item.is_some() && loop_data.current_loop.is_some() {
            handle_loop(graph, cx, loop_data, recursion_level);
        }
    }
    original_ret
}
