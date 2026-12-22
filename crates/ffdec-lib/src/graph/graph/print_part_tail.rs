// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch/advance tail of one `printGraph`
//! iteration (split of `print_graph_tail.rs`
//! for the layout limit).

use crate::graph::graph::GraphContext;
use crate::graph::graph::loop_local_data::LoopLocalData;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_len};

use super::handle_loop::handle_loop;
use super::print_branches::{HandlePartBranchesArgs, handle_part_branches};
use super::print_graph_tail::{advance_next, after_branches, linear_output_reset_needed};
use super::print_stmt_connected::stack_set_connected_stmt;

/// Mutable branch-phase locals of one iteration.
pub(crate) struct BranchState<'a> {
    pub parent: &'a Option<GraphPartRef>,
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
    pub recursion_level: i32,
}

/// Branch handling plus the post-branch tail.
pub(crate) fn finish_branches(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    branch_state: &mut BranchState<'_>,
) {
    handle_part_branches(HandlePartBranchesArgs {
        graph,
        cx,
        state,
        stack,
        part,
        parent: branch_state.parent,
        stop_part: branch_state.stop_part,
        stop_part_kind: branch_state.stop_part_kind,
        current_ret: branch_state.current_ret,
        ret_local: branch_state.ret_local,
        expression_stack_join: branch_state.expression_stack_join,
        recursion_level: branch_state.recursion_level,
    });
    after_branches(graph, cx, state, stack, part, branch_state.current_ret);
}

/// Arguments for [`part_tail`].
pub(crate) struct PhaseTailArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12, 'a13>
{
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub stack: &'a5 mut TranslateStack,
    pub part: &'a6 GraphPartRef,
    pub parent: &'a7 Option<GraphPartRef>,
    pub stop_part: &'a8 mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a9 mut Vec<StopPartKind>,
    pub current_ret: &'a10 mut StmtList,
    pub ret_local: &'a11 mut StmtList,
    pub expression_stack_join: &'a12 mut Option<GraphPartRef>,
    pub recursion_level: i32,
    pub loop_stack: &'a13 mut Vec<LoopLocalData>,
    pub parse_next: bool,
}

/// Branch tail + advance of one iteration;
/// yields the next `(parent, part, ret)` triple.
pub(crate) fn part_tail(
    args: PhaseTailArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Option<(GraphPartRef, GraphPartRef, StmtList)> {
    let PhaseTailArgs {
        graph,
        cx,
        state,
        stack,
        part,
        parent,
        stop_part,
        stop_part_kind,
        current_ret,
        ret_local,
        expression_stack_join,
        recursion_level,
        loop_stack,
        parse_next,
    } = args;
    if parse_next {
        stack_set_connected_stmt(graph, stack, current_ret, 0);
        let mut branch_state = BranchState {
            parent,
            stop_part,
            stop_part_kind,
            current_ret,
            ret_local,
            expression_stack_join,
            recursion_level,
        };
        finish_branches(graph, cx, state, stack, part, &mut branch_state);
    }
    advance_next(
        state,
        loop_stack,
        part,
        stop_part,
        stop_part_kind,
        ret_local,
        current_ret,
    )
}

/// Arguments for [`reset_linear_window`].
pub(crate) struct LinearResetArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub is_loop: bool,
    pub parent: Option<&'a1 GraphPartRef>,
    pub part: &'a2 GraphPartRef,
    pub current_ret: &'a3 StmtList,
    pub linear_output_start: &'a4 mut usize,
    pub last_translated_part: &'a5 mut Option<GraphPartRef>,
    pub expression_stack_join: &'a6 mut Option<GraphPartRef>,
}

/// Linear-window reset + current-parts clear.
pub(crate) fn reset_linear_window(args: &mut LinearResetArgs<'_, '_, '_, '_, '_, '_>) {
    if linear_output_reset_needed(
        args.is_loop,
        args.parent,
        args.last_translated_part.as_ref(),
        args.part,
        args.expression_stack_join.as_ref(),
    ) {
        *args.linear_output_start = sl_len(args.current_ret);
    }
    *args.last_translated_part = None;
    *args.expression_stack_join = None;
    let mut borrowed = args.current_ret.borrow_mut();
    borrowed.clear_current_parts();
}

/// Runs pending loop finalization over the
/// remaining loop stack.
pub(crate) fn finish_loops(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    loop_stack: &mut Vec<LoopLocalData>,
    recursion_level: i32,
) {
    while let Some(loop_data) = loop_stack.pop() {
        if loop_data.is_loop && loop_data.loop_item.is_some() && loop_data.current_loop.is_some() {
            handle_loop(graph, cx, loop_data, recursion_level);
        }
    }
}
