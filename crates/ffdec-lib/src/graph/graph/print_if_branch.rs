// SPDX-License-Identifier: LGPL-3.0-or-later
//! Two-way branch handling of `printGraph` (split of
//! `Graph.java`): common-part detection, always-break loop
//! recovery (second pass), ternar/short-circuit formation,
//! and `IfItem` creation.
//!
//! Documented deviations: `getNotCoerced() ==` identity checks
//! are approximated by type + value equality (Rust clones
//! boxes where Java aliases); `prepareShortCircuitCondition`
//! receives a snapshot of the current output (base hook is
//! identity); branch-stack-resistant tops have no ported
//! implementors yet, so the topBsr path is always empty.

use crate::graph::graph::form_if::FormIfOrShortCircuitArgs;
use crate::graph::graph::print_branches::DetectAlwaysBreakLoopsArgs;
use crate::graph::graph::print_stack_ref::PrintGraphArgs;
use std::rc::Rc;

use super::form_if::form_if_or_short_circuit;
use super::hooks::handle_ternar;
use super::hooks_dispatch::prepare_branch_local_data;
use super::print_branches::detect_always_break_loops;
use super::print_helpers::can_be_commaised;
use super::print_stack_ref::print_graph;
use super::print_stmt_connected::make_all_commands_cmd;
use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_loop::{invert_cond, stmt_cond_expr};
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{
    StmtList, sl_is_empty_list, sl_len, sl_pop, sl_push, sl_take_items, stmt_list_new,
};
use crate::ir::query::children;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

fn continue_loop_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::Continue { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

fn last_is_push(list: &StmtList) -> bool {
    list.borrow()
        .items()
        .last()
        .is_some_and(|last| matches!(last, Stmt::Push { .. }))
}

fn last_is_continue(list: &StmtList) -> Option<i64> {
    list.borrow().items().last().and_then(continue_loop_id)
}

/// Whether an expression tree contains an unresolved
/// pop (Java `containsStackOperations` over the ternar).
fn expr_contains_pop(expr: &ExprRef, seen: &mut Vec<usize>) -> bool {
    let addr = Rc::as_ptr(expr).cast::<()>() as usize;
    if seen.contains(&addr) {
        return false;
    }
    seen.push(addr);
    matches!(expr.kind, ExprKind::Pop(None, _))
        || children(expr)
            .iter()
            .any(|child| expr_contains_pop(child, seen))
}

/// Arguments for [`handle_if_branch`].
pub struct HandleIfBranchArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub stack: &'a5 mut TranslateStack,
    pub part: &'a6 GraphPartRef,
    pub stop_part: &'a7 [GraphPartRef],
    pub stop_part_kind: &'a8 [StopPartKind],
    pub current_ret: &'a9 mut StmtList,
    pub ret_local: &'a10 mut StmtList,
    pub expression_stack_join: &'a11 mut Option<GraphPartRef>,
    pub recursion_level: i32,
}

#[expect(
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn handle_if_branch(args: HandleIfBranchArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>) {
    let HandleIfBranchArgs {
        graph,
        cx,
        state,
        stack,
        part,
        stop_part,
        stop_part_kind,
        current_ret,
        ret_local,
        expression_stack_join,
        recursion_level,
    } = args;
    let Some(setup) = super::print_if_setup::phase_if_setup(graph, cx, stack, part, current_ret)
    else {
        return;
    };
    let super::print_if_setup::IfSetup {
        code,
        mut expr,
        nps,
        branches_empty,
        mut next,
        shared_exit,
    } = setup;
    // Always-break loop recovery (Java inline phase).
    let has_second_pass = cx.local_data.borrow().second_pass_data().is_some();
    if has_second_pass && next.is_some() {
        detect_always_break_loops(DetectAlwaysBreakLoopsArgs {
            graph,
            cx,
            state,
            part,
            nps: &nps,
            next: &mut next,
            shared_exit: &shared_exit,
            current_ret,
            ret_local,
            stop_part,
            stop_part_kind,
            recursion_level,
        });
    }
    let mut true_stack = stack.clone();
    let mut false_stack = stack.clone();
    true_stack.clear();
    false_stack.clear();
    if branches_empty {
        next = Some(nps[0].clone());
    }
    let mut has_on_true = next
        .as_ref()
        .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[1]));
    let mut has_on_false = next
        .as_ref()
        .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[0]));
    if nps[1].borrow().start >= code.size() || nps[0].borrow().start >= code.size() {
        next = None;
        has_on_true = true;
        has_on_false = true;
    }
    let mut stop2 = stop_part.to_vec();
    let mut kinds2 = stop_part_kind.to_vec();
    if !branches_empty && let Some(next_part) = &next {
        stop2.push(next_part.clone());
        kinds2.push(StopPartKind::BlockClose);
    }
    // Java passes prepareBranchLocalData(localData) for
    // each branch (Graph.java:5528,5533). The base hook is
    // identity; the AVM2 override copies the local scope
    // stack, so a popscope in one branch cannot drain the
    // scope the sibling branch (or the join) still reads.
    let mut on_true = stmt_list_new();
    if !branches_empty && has_on_true {
        let branch_data = prepare_branch_local_data(graph, cx.local_data);
        let mut branch_cx = PrintCx {
            has_empty_stack_pops: cx.has_empty_stack_pops,
            found_gotos: &mut *cx.found_gotos,
            part_codes: &mut *cx.part_codes,
            part_code_pos: &mut *cx.part_code_pos,
            visited: &mut *cx.visited,
            local_data: &branch_data,
            all_parts: cx.all_parts,
            loops: &mut *cx.loops,
            throw_states: &mut *cx.throw_states,
            static_operation: cx.static_operation,
            path: cx.path,
        };
        on_true = print_graph(PrintGraphArgs {
            graph,
            cx: &mut branch_cx,
            stack: &mut true_stack,
            parent: Some(part.clone()),
            part: Some(nps[1].clone()),
            stop_part: Some(stop2.clone()),
            stop_part_kind: Some(kinds2.clone()),
            ret: None,
            recursion_level: recursion_level + 1,
        });
    }
    let mut on_false = stmt_list_new();
    if !branches_empty && has_on_false {
        let branch_data = prepare_branch_local_data(graph, cx.local_data);
        let mut branch_cx = PrintCx {
            has_empty_stack_pops: cx.has_empty_stack_pops,
            found_gotos: &mut *cx.found_gotos,
            part_codes: &mut *cx.part_codes,
            part_code_pos: &mut *cx.part_code_pos,
            visited: &mut *cx.visited,
            local_data: &branch_data,
            all_parts: cx.all_parts,
            loops: &mut *cx.loops,
            throw_states: &mut *cx.throw_states,
            static_operation: cx.static_operation,
            path: cx.path,
        };
        on_false = print_graph(PrintGraphArgs {
            graph,
            cx: &mut branch_cx,
            stack: &mut false_stack,
            parent: Some(part.clone()),
            part: Some(nps[0].clone()),
            stop_part: Some(stop2),
            stop_part_kind: Some(kinds2),
            ret: None,
            recursion_level: recursion_level + 1,
        });
    }
    let branches_leave_values = true_stack.size() > 0 && true_stack.size() == false_stack.size();
    make_all_commands_cmd(graph, cx, &on_true, &mut true_stack);
    make_all_commands_cmd(graph, cx, &on_false, &mut false_stack);
    let _ = branches_leave_values;
    let mut add_after_if: Option<Stmt> = None;
    if let (Some(true_id), Some(false_id)) =
        (last_is_continue(&on_true), last_is_continue(&on_false))
        && true_id == false_id
    {
        add_after_if = sl_pop(&on_true);
        let _ = sl_pop(&on_false);
    }
    let mut made_ternar = false;
    if !sl_is_empty_list(&on_true)
        && !sl_is_empty_list(&on_false)
        && last_is_push(&on_true)
        && last_is_push(&on_false)
        && can_be_commaised(on_true.borrow().items())
        && can_be_commaised(on_false.borrow().items())
    {
        let ternar_on_true = push_value_as_ternar_branch(&on_true);
        let ternar_on_false = push_value_as_ternar_branch(&on_false);
        if let (Some(on_true_value), Some(on_false_value)) = (ternar_on_true, ternar_on_false) {
            let both_single = sl_len(&on_true) == 1 && sl_len(&on_false) == 1;
            let cond_inv = invert_cond(&expr);
            let contains_ops = expr_contains_pop(&cond_inv, &mut Vec::new())
                || expr_contains_pop(&on_true_value, &mut Vec::new())
                || expr_contains_pop(&on_false_value, &mut Vec::new());
            let result = handle_ternar(graph, cond_inv, on_true_value, on_false_value);
            stack.push_ir_only(result);
            if next
                .as_ref()
                .is_some_and(|next_part| next_part.borrow().refs.len() == 2)
                && both_single
                && !contains_ops
            {
                expression_stack_join.clone_from(&next);
            }
            made_ternar = true;
        }
    }
    if !made_ternar {
        form_if_or_short_circuit(FormIfOrShortCircuitArgs {
            graph,
            cx,
            state,
            stack,
            part,
            current_ret,
            expr: &mut expr,
            on_true: &mut on_true,
            on_false: &mut on_false,
            nps: &nps,
        });
    }
    if let Some(after) = add_after_if {
        sl_push(current_ret, after);
    }
    if let Some(next_part) = next {
        state.next_one_part = Some(next_part);
    }
}

fn push_value_as_ternar_branch(list: &StmtList) -> Option<ExprRef> {
    let items = sl_take_items(list);
    let last_item = items.last()?;
    let Stmt::Push {
        value: Some(value), ..
    } = last_item
    else {
        return None;
    };
    if items.len() > 1 {
        Some(Expr::new(ExprKind::Comma(
            items.iter().map(stmt_cond_expr).collect(),
        )))
    } else {
        Some(value.clone())
    }
}

#[must_use]
pub fn base_handle_ternar(
    graph: &GraphContext,
    condition: &ExprRef,
    on_true: ExprRef,
    on_false: ExprRef,
) -> ExprRef {
    let _ = graph;
    Expr::at(
        ExprKind::Conditional {
            cond: condition.clone(),
            then_: on_true,
            else_: on_false,
        },
        condition.line,
    )
}
