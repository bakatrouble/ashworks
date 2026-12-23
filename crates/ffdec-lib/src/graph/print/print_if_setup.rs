// SPDX-License-Identifier: LGPL-3.0-or-later
//! Setup phase of `handle_if_branch` (split of
//! `print_if_branch.rs` for the layout limit):
//! if-expression, next parts, common part, and the
//! shared terminal-exit candidate.

use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::print::print_branches::{AlwaysBreakInputs, AlwaysBreakOutputs};
use crate::graph::print::print_state::{PrintCx, PrintState};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use crate::graph::print::print_branches::detect_always_break_loops;

use crate::graph::graph_part::reachability::LeadsToInputs;

use crate::graph::graph_part::reachability::leads_to;
use crate::graph::hooks::graph_hooks_base::is_terminal_exit_part;
use crate::graph::hooks::hooks_dispatch::get_next_parts;
use crate::graph::hooks::loop_hooks::get_if_expression;
use crate::graph::ir::ExprRef;
use crate::graph::reachability::reachable_parts::get_common_part;

pub(super) struct IfSetup {
    pub(super) code: Rc<dyn GraphSource>,
    pub(super) expr: ExprRef,
    pub(super) nps: Vec<GraphPartRef>,
    pub(super) branches_empty: bool,
    pub(super) next: Option<GraphPartRef>,
    pub(super) shared_exit: Option<GraphPartRef>,
}

pub(super) fn phase_if_setup(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    current_ret: &mut StmtList,
) -> Option<IfSetup> {
    let code = graph.code.clone()?;
    // Java passes the live output list (the AVM2
    // override may append a dup setlocal clone).
    let expr = ({
        let local_borrowed = cx.inputs.local_data.borrow();
        let mut borrowed = current_ret.borrow_mut();
        get_if_expression(graph, &*local_borrowed, stack, borrowed.items_mut())
    })?;
    let nps = get_next_parts(graph, &*cx.inputs.local_data.borrow(), part);
    if nps.len() != 2 {
        return None;
    }
    let branches_empty = Rc::ptr_eq(&nps[0], &nps[1]);
    let next = get_common_part(
        graph,
        &*cx.inputs.local_data.borrow(),
        Some(part),
        &nps,
        cx.output.loops.as_slice(),
        &*cx.inputs.throw_states,
    );
    // Shared terminal-exit candidate (second pass data).
    let mut shared_exit: Option<GraphPartRef> = None;
    {
        let local_borrowed = cx.inputs.local_data.borrow();
        if next.is_some()
            && let Some(second_pass) = local_borrowed.second_pass_data()
            && !second_pass.goto_target_ips.is_empty()
            && !second_pass.goto_target_ips.contains(
                &crate::helpers::expect_some(next.as_ref(), "checked")
                    .borrow()
                    .start,
            )
            && is_terminal_exit_part(
                graph,
                &*local_borrowed,
                crate::helpers::expect_some(next.as_ref(), "checked"),
                &*cx.inputs.throw_states,
            )
        {
            for candidate in cx.inputs.all_parts {
                if !second_pass
                    .goto_target_ips
                    .contains(&candidate.borrow().start)
                    || !is_terminal_exit_part(
                        graph,
                        &*local_borrowed,
                        candidate,
                        &*cx.inputs.throw_states,
                    )
                {
                    continue;
                }
                let mut common = true;
                for branch in &nps {
                    if !Rc::ptr_eq(branch, candidate)
                        && !leads_to(LeadsToInputs {
                            local_data: &*local_borrowed,
                            gr: graph,
                            code: code.as_ref(),
                            from: branch,
                            part: candidate,
                            loops: cx.output.loops.as_slice(),
                            throw_states: &*cx.inputs.throw_states,
                            first_can_be_loop_continue: false,
                        })
                    {
                        common = false;
                        break;
                    }
                }
                if common {
                    if shared_exit.is_some() {
                        shared_exit = None;
                        break;
                    }
                    shared_exit = Some(candidate.clone());
                }
            }
        }
    }
    Some(IfSetup {
        code,
        expr,
        nps,
        branches_empty,
        next,
        shared_exit,
    })
}

/// Read-only branch inputs of [`handle_if_branch_flags`].
pub(super) struct IfBranchInputs<'a> {
    pub(super) part: &'a GraphPartRef,
    pub(super) nps: &'a [GraphPartRef],
    pub(super) shared_exit: &'a Option<GraphPartRef>,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
    pub(super) recursion_level: i32,
    pub(super) code: &'a Rc<dyn GraphSource>,
    pub(super) branches_empty: bool,
}

/// Mutable branch outputs of [`handle_if_branch_flags`].
pub(super) struct IfBranchOutputs<'a> {
    pub(super) next: &'a mut Option<GraphPartRef>,
    pub(super) current_ret: &'a mut StmtList,
    pub(super) ret_local: &'a mut StmtList,
    pub(super) stack: &'a mut TranslateStack,
}

/// Flags/stacks bundle of [`handle_if_branch_flags`].
pub(super) struct IfBranchFlags {
    pub(super) has_on_true: bool,
    pub(super) has_on_false: bool,
    pub(super) stop2: Vec<GraphPartRef>,
    pub(super) kinds2: Vec<StopPartKind>,
    pub(super) true_stack: TranslateStack,
    pub(super) false_stack: TranslateStack,
}

/// Always-break recovery + branch flags of
/// [`handle_if_branch`].
pub(super) fn handle_if_branch_flags(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    inputs: &IfBranchInputs<'_>,
    outputs: &mut IfBranchOutputs<'_>,
) -> IfBranchFlags {
    let part = inputs.part;
    let nps = inputs.nps;
    let shared_exit = inputs.shared_exit;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let recursion_level = inputs.recursion_level;
    let code = inputs.code;
    let branches_empty = inputs.branches_empty;
    let next = &mut *outputs.next;
    let current_ret = &mut *outputs.current_ret;
    let ret_local = &mut *outputs.ret_local;
    let stack = &mut *outputs.stack;
    // Always-break loop recovery (Java inline phase).
    let has_second_pass = cx.inputs.local_data.borrow().second_pass_data().is_some();
    if has_second_pass && next.is_some() {
        detect_always_break_loops(
            graph,
            cx,
            state,
            &AlwaysBreakInputs {
                part,
                nps,
                shared_exit,
                stop_part,
                stop_part_kind,
                recursion_level,
            },
            &mut AlwaysBreakOutputs {
                next: &mut *next,
                current_ret: &mut *current_ret,
                ret_local: &mut *ret_local,
            },
        );
    }
    let mut true_stack = stack.clone();
    let mut false_stack = stack.clone();
    true_stack.clear();
    false_stack.clear();
    if branches_empty {
        *next = Some(nps[0].clone());
    }
    let mut has_on_true = next
        .as_ref()
        .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[1]));
    let mut has_on_false = next
        .as_ref()
        .is_none_or(|next_part| !Rc::ptr_eq(next_part, &nps[0]));
    if nps[1].borrow().start >= code.size() || nps[0].borrow().start >= code.size() {
        *next = None;
        has_on_true = true;
        has_on_false = true;
    }
    let mut stop2 = stop_part.to_vec();
    let mut kinds2 = stop_part_kind.to_vec();
    if !branches_empty && let Some(next_part) = &*next {
        stop2.push(next_part.clone());
        kinds2.push(StopPartKind::BlockClose);
    }
    IfBranchFlags {
        has_on_true,
        has_on_false,
        stop2,
        kinds2,
        true_stack,
        false_stack,
    }
}
