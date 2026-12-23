// SPDX-License-Identifier: LGPL-3.0-or-later
//! Branch-print/ternar/finish helpers of
//! `handle_if_branch` (split for the layout limit).

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::ifs::form_if::{FormIfOrShortCircuitInputs, FormIfOrShortCircuitOutputs};
use crate::graph::ir::print_arena::{
    StmtList, empty_stmt_list, sl_is_empty_list, sl_len, sl_pop, sl_push,
};
use crate::graph::ir::{ExprRef, Stmt};
use crate::graph::loops::handle_loop::invert_cond;
use crate::graph::print::print_state::{PrintCx, PrintInputs, PrintOutput, PrintState};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::print_stack_ref::{PrintGraphInputs, print_graph};
use crate::graph::hooks::graph_hooks_base::can_be_commaised;
use crate::graph::hooks::hooks_dispatch::prepare_branch_local_data;
use crate::graph::hooks::loop_hooks::handle_ternar;
use crate::graph::ifs::form_if::form_if_or_short_circuit;
use crate::graph::print::print_if_branch::{
    expr_contains_pop, last_is_continue, last_is_push, push_value_as_ternar_branch,
};
use crate::graph::print::print_stmt_connected::make_all_commands_cmd;

/// Arguments for [`handle_if_print_one_branch`].
pub(super) struct IfBranchPrintInputs<'a, 'b> {
    pub(super) graph: &'a mut GraphContext,
    pub(super) cx: &'a mut PrintCx<'b>,
    pub(super) stack: &'a mut TranslateStack,
    pub(super) parent: &'a GraphPartRef,
    pub(super) part: &'a GraphPartRef,
    pub(super) stop2: Vec<GraphPartRef>,
    pub(super) kinds2: Vec<StopPartKind>,
    pub(super) recursion_level: i32,
}

/// One-branch printing of [`handle_if_branch`].
pub(super) fn handle_if_print_one_branch(args: IfBranchPrintInputs) -> StmtList {
    let IfBranchPrintInputs {
        graph,
        cx,
        stack,
        parent,
        part,
        stop2,
        kinds2,
        recursion_level,
    } = args;
    // Java passes prepareBranchLocalData(localData) for
    // each branch (Graph.java:5528,5533). The base hook is
    // identity; the AVM2 override copies the local scope
    // stack, so a popscope in one branch cannot drain the
    // scope the sibling branch (or the join) still reads.
    let branch_data = prepare_branch_local_data(graph, cx.inputs.local_data);
    let mut branch_cx = PrintCx {
        output: PrintOutput {
            found_gotos: &mut *cx.output.found_gotos,
            part_codes: &mut *cx.output.part_codes,
            part_code_pos: &mut *cx.output.part_code_pos,
            visited: &mut *cx.output.visited,
            loops: &mut *cx.output.loops,
        },
        inputs: PrintInputs {
            has_empty_stack_pops: cx.inputs.has_empty_stack_pops,
            local_data: &branch_data,
            all_parts: cx.inputs.all_parts,
            throw_states: &mut *cx.inputs.throw_states,
            static_operation: cx.inputs.static_operation,
            path: cx.inputs.path,
        },
    };
    print_graph(
        graph,
        &mut branch_cx,
        stack,
        &PrintGraphInputs {
            parent: Some(parent.clone()),
            part: Some(part.clone()),
            stop_part: Some(stop2),
            stop_part_kind: Some(kinds2),
            ret: None,
            recursion_level: recursion_level + 1,
        },
    )
}

/// Ternary phase of [`handle_if_branch`]; returns the
/// after-if stmt and whether a ternary was made.
pub(super) fn handle_if_ternar_phase(
    graph: &mut GraphContext,
    expr: &ExprRef,
    on_true: &mut StmtList,
    on_false: &mut StmtList,
    stack: &mut TranslateStack,
    next: Option<&GraphPartRef>,
    expression_stack_join: &mut Option<GraphPartRef>,
) -> (Option<Stmt>, bool) {
    let mut add_after_if: Option<Stmt> = None;
    if let (Some(true_id), Some(false_id)) = (last_is_continue(on_true), last_is_continue(on_false))
        && true_id == false_id
    {
        add_after_if = sl_pop(on_true);
        let _ = sl_pop(on_false);
    }
    let mut made_ternar = false;
    if !sl_is_empty_list(on_true)
        && !sl_is_empty_list(on_false)
        && last_is_push(on_true)
        && last_is_push(on_false)
        && can_be_commaised(on_true.borrow().items())
        && can_be_commaised(on_false.borrow().items())
    {
        let ternar_on_true = push_value_as_ternar_branch(on_true);
        let ternar_on_false = push_value_as_ternar_branch(on_false);
        if let (Some(on_true_value), Some(on_false_value)) = (ternar_on_true, ternar_on_false) {
            let both_single = sl_len(on_true) == 1 && sl_len(on_false) == 1;
            let cond_inv = invert_cond(expr);
            let contains_ops = expr_contains_pop(&cond_inv, &mut Vec::new())
                || expr_contains_pop(&on_true_value, &mut Vec::new())
                || expr_contains_pop(&on_false_value, &mut Vec::new());
            let result = handle_ternar(graph, cond_inv, on_true_value, on_false_value);
            stack.push_ir_only(result);
            if next.is_some_and(|next_part| next_part.borrow().refs.len() == 2)
                && both_single
                && !contains_ops
            {
                *expression_stack_join = next.cloned();
            }
            made_ternar = true;
        }
    }
    (add_after_if, made_ternar)
}

/// Read-only inputs of [`handle_if_finish`].
pub(super) struct IfFinishInputs<'a> {
    pub(super) part: &'a GraphPartRef,
    pub(super) nps: &'a [GraphPartRef],
    pub(super) made_ternar: bool,
    pub(super) add_after_if: Option<Stmt>,
    pub(super) next: Option<GraphPartRef>,
}

/// Mutable outputs of [`handle_if_finish`].
pub(super) struct IfFinishOutputs<'a> {
    pub(super) current_ret: &'a mut StmtList,
    pub(super) expr: &'a mut ExprRef,
    pub(super) on_true: &'a mut StmtList,
    pub(super) on_false: &'a mut StmtList,
}

/// Finish tail of [`handle_if_branch`].
pub(super) fn handle_if_finish(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    inputs: &IfFinishInputs<'_>,
    outputs: &mut IfFinishOutputs<'_>,
) {
    let part = inputs.part;
    let nps = inputs.nps;
    let made_ternar = inputs.made_ternar;
    let add_after_if = inputs.add_after_if.clone();
    let next = inputs.next.clone();
    let current_ret = &mut *outputs.current_ret;
    let expr = &mut *outputs.expr;
    let on_true = &mut *outputs.on_true;
    let on_false = &mut *outputs.on_false;
    if !made_ternar {
        form_if_or_short_circuit(
            graph,
            cx,
            stack,
            &FormIfOrShortCircuitInputs {
                part,
                current_ret,
                nps,
            },
            &mut FormIfOrShortCircuitOutputs {
                expr,
                on_true,
                on_false,
            },
        );
    }
    if let Some(after) = add_after_if {
        sl_push(current_ret, after);
    }
    if let Some(next_part) = next {
        state.next_one_part = Some(next_part);
    }
}

/// Branch command finalization of [`handle_if_branch`].
pub(super) fn handle_if_make_all(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    on_true: &StmtList,
    true_stack: &mut TranslateStack,
    on_false: &StmtList,
    false_stack: &mut TranslateStack,
) {
    let branches_leave_values = true_stack.size() > 0 && true_stack.size() == false_stack.size();
    make_all_commands_cmd(graph, cx, on_true, true_stack);
    make_all_commands_cmd(graph, cx, on_false, false_stack);
    let _ = branches_leave_values;
}

/// Read-only inputs of [`handle_if_print_branches`].
pub(super) struct IfBranchesPrintInputs<'a> {
    pub(super) part: &'a GraphPartRef,
    pub(super) nps: &'a [GraphPartRef],
    pub(super) branches_empty: bool,
    pub(super) has_on_true: bool,
    pub(super) has_on_false: bool,
    pub(super) stop2: Vec<GraphPartRef>,
    pub(super) kinds2: Vec<StopPartKind>,
    pub(super) recursion_level: i32,
}

/// Both-branch printing of [`handle_if_branch`].
pub(super) fn handle_if_print_branches(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    true_stack: &mut TranslateStack,
    false_stack: &mut TranslateStack,
    inputs: &IfBranchesPrintInputs<'_>,
) -> (StmtList, StmtList) {
    let part = inputs.part;
    let nps = inputs.nps;
    let branches_empty = inputs.branches_empty;
    let has_on_true = inputs.has_on_true;
    let has_on_false = inputs.has_on_false;
    let stop2 = inputs.stop2.clone();
    let kinds2 = inputs.kinds2.clone();
    let recursion_level = inputs.recursion_level;
    let mut on_true = empty_stmt_list();
    if !branches_empty && has_on_true {
        on_true = handle_if_print_one_branch(IfBranchPrintInputs {
            graph,
            cx,
            stack: true_stack,
            parent: part,
            part: &nps[1],
            stop2: stop2.clone(),
            kinds2: kinds2.clone(),
            recursion_level,
        });
    }
    let mut on_false = empty_stmt_list();
    if !branches_empty && has_on_false {
        on_false = handle_if_print_one_branch(IfBranchPrintInputs {
            graph,
            cx,
            stack: false_stack,
            parent: part,
            part: &nps[0],
            stop2,
            kinds2,
            recursion_level,
        });
    }
    (on_true, on_false)
}
