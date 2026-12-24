// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch/advance tail of one `printGraph`
//! iteration (split of `loop_precontinue.rs`
//! for the layout limit).

use crate::GraphContext;
use crate::graph_part::GraphPartRef;
use crate::ir::print_arena::{StmtList, sl_len};
use crate::loops::loop_local_data::LoopLocalData;
use crate::print::print_state::{PrintCx, PrintState};
use crate::stop_part_kind::StopPartKind;
use crate::translate_stack::TranslateStack;

use super::print_branches::{GraphPartBranchInputs, GraphPartBranchOutputs, handle_part_branches};
use crate::loops::handle_loop::handle_loop;
use crate::loops::loop_precontinue::{advance_next, after_branches, linear_output_reset_needed};
use crate::print::print_stmt_connected::{stack_restore_connected_stmt, stack_set_connected_stmt};

/// Mutable branch-phase locals of one iteration.
pub struct BranchState<'a> {
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
    pub recursion_level: i32,
}

/// Branch handling plus the post-branch tail.
pub fn finish_branches(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    branch_state: &mut BranchState<'_>,
) {
    handle_part_branches(
        graph,
        cx,
        state,
        stack,
        &GraphPartBranchInputs {
            part,
            recursion_level: branch_state.recursion_level,
        },
        &mut GraphPartBranchOutputs {
            stop_part: branch_state.stop_part,
            stop_part_kind: branch_state.stop_part_kind,
            current_ret: branch_state.current_ret,
            ret_local: branch_state.ret_local,
            expression_stack_join: branch_state.expression_stack_join,
        },
    );
    after_branches(graph, cx, state, stack, part, branch_state.current_ret);
}

/// Read-only inputs of [`part_tail`].
pub struct PhaseTailInputs {
    pub recursion_level: i32,
    pub parse_next: bool,
}

/// Mutable outputs of [`part_tail`].
pub struct PhaseTailOutputs<'a> {
    pub stop_part: &'a mut Vec<GraphPartRef>,
    pub stop_part_kind: &'a mut Vec<StopPartKind>,
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
    pub loop_stack: &'a mut Vec<LoopLocalData>,
}

/// Branch tail + advance of one iteration;
/// yields the next `(parent, part, ret)` triple.
pub fn advance_print_cursor(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    inputs: &PhaseTailInputs,
    outputs: &mut PhaseTailOutputs<'_>,
) -> Option<(GraphPartRef, GraphPartRef, StmtList)> {
    let recursion_level = inputs.recursion_level;
    let parse_next = inputs.parse_next;
    let stop_part = &mut *outputs.stop_part;
    let stop_part_kind = &mut *outputs.stop_part_kind;
    let current_ret = &mut *outputs.current_ret;
    let ret_local = &mut *outputs.ret_local;
    let expression_stack_join = &mut *outputs.expression_stack_join;
    let loop_stack = &mut *outputs.loop_stack;
    if parse_next {
        stack_set_connected_stmt(graph, stack, current_ret, 0);
        let mut branch_state = BranchState {
            stop_part,
            stop_part_kind,
            current_ret,
            ret_local,
            expression_stack_join,
            recursion_level,
        };
        finish_branches(graph, cx, state, stack, part, &mut branch_state);
    } else {
        // The part was handled by the check hook (e.g. a try
        // assembled by `checkTry`): its setup checkout is still
        // pending on the stack, and `finish_branches` (which
        // restores it via `after_branches`) is skipped — restore
        // here so the checked-out items precede the handled
        // part's output in the list.
        stack_restore_connected_stmt(graph, stack, current_ret);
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
pub struct LinearResetInputs<'a> {
    pub is_loop: bool,
    pub parent: Option<&'a GraphPartRef>,
    pub part: &'a GraphPartRef,
    pub current_ret: &'a StmtList,
    pub linear_output_start: &'a mut usize,
    pub last_translated_part: &'a mut Option<GraphPartRef>,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
}

/// [`reset_linear_window`] over plain arguments.
pub fn reset_linear_window_for(
    state: &PrintState,
    parent: Option<&GraphPartRef>,
    part: &GraphPartRef,
    current_ret: &StmtList,
    linear_output_start: &mut usize,
    last_translated_part: &mut Option<GraphPartRef>,
    expression_stack_join: &mut Option<GraphPartRef>,
) {
    reset_linear_window(&mut LinearResetInputs {
        is_loop: state.is_loop,
        parent,
        part,
        current_ret,
        linear_output_start,
        last_translated_part,
        expression_stack_join,
    });
}

/// Linear-window reset + current-parts clear.
pub fn reset_linear_window(args: &mut LinearResetInputs) {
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
pub fn finish_loops(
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
