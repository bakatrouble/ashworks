// SPDX-License-Identifier: LGPL-3.0-or-later
//! Setup phase of `handle_if_branch` (split of
//! `print_if_branch.rs` for the layout limit):
//! if-expression, next parts, common part, and the
//! shared terminal-exit candidate.

use crate::graph::graph_part::reachability::LeadsToArgs;
use std::rc::Rc;

use super::hooks::get_if_expression;
use super::hooks_dispatch::get_next_parts;
use super::print_helpers::is_terminal_exit_part;
use super::reachability::get_common_part;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_source::GraphSource;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::ExprRef;
use crate::ir::print_arena::StmtList;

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
        let local_borrowed = cx.local_data.borrow();
        let mut borrowed = current_ret.borrow_mut();
        get_if_expression(graph, &*local_borrowed, stack, borrowed.items_mut())
    })?;
    let nps = get_next_parts(graph, &*cx.local_data.borrow(), part);
    if nps.len() != 2 {
        return None;
    }
    let branches_empty = Rc::ptr_eq(&nps[0], &nps[1]);
    let next = get_common_part(
        graph,
        &*cx.local_data.borrow(),
        Some(part),
        &nps,
        cx.loops.as_slice(),
        &*cx.throw_states,
    );
    // Shared terminal-exit candidate (second pass data).
    let mut shared_exit: Option<GraphPartRef> = None;
    {
        let local_borrowed = cx.local_data.borrow();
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
                &*cx.throw_states,
            )
        {
            for candidate in cx.all_parts {
                if !second_pass
                    .goto_target_ips
                    .contains(&candidate.borrow().start)
                    || !is_terminal_exit_part(graph, &*local_borrowed, candidate, &*cx.throw_states)
                {
                    continue;
                }
                let mut common = true;
                for branch in &nps {
                    if !Rc::ptr_eq(branch, candidate)
                        && !leads_to(LeadsToArgs {
                            local_data: &*local_borrowed,
                            gr: graph,
                            code: code.as_ref(),
                            from: branch,
                            part: candidate,
                            loops: cx.loops.as_slice(),
                            throw_states: &*cx.throw_states,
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
