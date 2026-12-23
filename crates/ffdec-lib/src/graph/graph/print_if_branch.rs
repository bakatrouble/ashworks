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

use std::rc::Rc;

use super::print_if_branch_helpers::{
    IfBranchesPrintArgs, IfFinishArgs, handle_if_finish, handle_if_make_all,
    handle_if_print_branches, handle_if_ternar_phase,
};
use super::print_if_setup::{
    IfBranchFlags, IfBranchInputs, IfBranchOutputs, handle_if_branch_flags,
};
use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_loop::stmt_cond_expr;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_take_items};
use crate::ir::query::children;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

fn continue_loop_id(stmt: &Stmt) -> Option<i64> {
    match stmt {
        Stmt::Continue { loop_id, .. } => Some(*loop_id),
        _ => None,
    }
}

pub(super) fn last_is_push(list: &StmtList) -> bool {
    list.borrow()
        .items()
        .last()
        .is_some_and(|last| matches!(last, Stmt::Push { .. }))
}

pub(super) fn last_is_continue(list: &StmtList) -> Option<i64> {
    list.borrow().items().last().and_then(continue_loop_id)
}

/// Whether an expression tree contains an unresolved
/// pop (Java `containsStackOperations` over the ternar).
pub(super) fn expr_contains_pop(expr: &ExprRef, seen: &mut Vec<usize>) -> bool {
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
pub struct HandleIfBranchArgs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub state: &'a mut PrintState,
    pub stack: &'a mut TranslateStack,
    pub part: &'a GraphPartRef,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub current_ret: &'a mut StmtList,
    pub ret_local: &'a mut StmtList,
    pub expression_stack_join: &'a mut Option<GraphPartRef>,
    pub recursion_level: i32,
}

pub fn handle_if_branch(args: HandleIfBranchArgs) {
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
    let IfBranchFlags {
        has_on_true,
        has_on_false,
        stop2,
        kinds2,
        mut true_stack,
        mut false_stack,
    } = handle_if_branch_flags(
        &mut *graph,
        &mut *cx,
        &mut *state,
        &IfBranchInputs {
            part,
            nps: &nps,
            shared_exit: &shared_exit,
            stop_part,
            stop_part_kind,
            recursion_level,
            code: &code,
            branches_empty,
        },
        &mut IfBranchOutputs {
            next: &mut next,
            current_ret,
            ret_local,
            stack: &mut *stack,
        },
    );
    // Java passes prepareBranchLocalData(localData) for
    // each branch (Graph.java:5528,5533). The base hook is
    // identity; the AVM2 override copies the local scope
    // stack, so a popscope in one branch cannot drain the
    // scope the sibling branch (or the join) still reads.
    let (mut on_true, mut on_false) = handle_if_print_branches(IfBranchesPrintArgs {
        graph: &mut *graph,
        cx: &mut *cx,
        part,
        nps: &nps,
        branches_empty,
        has_on_true,
        has_on_false,
        true_stack: &mut true_stack,
        false_stack: &mut false_stack,
        stop2,
        kinds2,
        recursion_level,
    });
    handle_if_make_all(
        graph,
        cx,
        &on_true,
        &mut true_stack,
        &on_false,
        &mut false_stack,
    );
    let (add_after_if, made_ternar) = handle_if_ternar_phase(
        graph,
        &expr,
        &mut on_true,
        &mut on_false,
        stack,
        next.as_ref(),
        expression_stack_join,
    );
    handle_if_finish(IfFinishArgs {
        graph: &mut *graph,
        cx: &mut *cx,
        state: &mut *state,
        stack: &mut *stack,
        part,
        current_ret,
        expr: &mut expr,
        on_true: &mut on_true,
        on_false: &mut on_false,
        nps: &nps,
        made_ternar,
        add_after_if,
        next,
    });
}

pub(super) fn push_value_as_ternar_branch(list: &StmtList) -> Option<ExprRef> {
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
