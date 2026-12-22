// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break-part/order/case helpers of `handleSwitch`
//! (split for the layout limit).

use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_switch_cases::PrintSwitchCaseCommandsArgs;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::{LeadsToArgs, leads_to};
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::handle_switch_cases::{merge_single_break_case_runs, print_switch_case_commands};
use super::hooks_dispatch::check_loop;
use crate::graph::graph_source::GraphSource;
use crate::ir::process_switches::fix_switch_end;
use crate::ir::{ExprRef, Stmt, SwitchCase};

use super::common_part::get_most_common_part_inner;
use super::handle_switch::unique_parts;
use super::handle_switch_cases::{have_independent_switch_cases, sort_switch_case_bodies};
use super::hooks::is_part_return_only;

/// Break-part selection of [`handle_switch`].
pub(super) fn handle_switch_break_part(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    case_body_parts: &[GraphPartRef],
    case_entries: &[GraphPartRef],
    independent_case_tail: Option<&GraphPartRef>,
    terminal_cases: bool,
) -> Option<GraphPartRef> {
    let mut break_part = if let Some(tail) = independent_case_tail {
        Some(tail.clone())
    } else if terminal_cases {
        None
    } else {
        get_most_common_part_inner(
            graph,
            &*cx.local_data.borrow(),
            case_body_parts,
            cx.loops.as_slice(),
            &*cx.throw_states,
            case_entries,
        )
    };
    if let Some(break_candidate) = &break_part
        && is_part_return_only(graph, break_candidate)
    {
        let mut continuing_cases = unique_parts(case_body_parts);
        let case_count = continuing_cases.len();
        continuing_cases.retain(|part| !is_part_return_only(graph, part));
        if continuing_cases.len() > 1
            && continuing_cases.len() < case_count
            && let Some(shared_tail) = get_most_common_part_inner(
                graph,
                &*cx.local_data.borrow(),
                &continuing_cases,
                cx.loops.as_slice(),
                &*cx.throw_states,
                case_entries,
            )
        {
            break_part = Some(shared_tail);
        }
    }
    break_part
}

/// Case-body ordering of [`handle_switch`].
pub(super) fn handle_switch_case_bodies_order(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    code: &Rc<dyn GraphSource>,
    case_body_parts: &[GraphPartRef],
    break_part: Option<&GraphPartRef>,
    independent_cases: bool,
) -> (Vec<GraphPartRef>, Option<Vec<GraphPartRef>>) {
    let mut case_bodies = unique_parts(case_body_parts);
    let mut cases_reaching_tail: Option<Vec<GraphPartRef>> = None;
    if !independent_cases
        && case_bodies.len() > 1
        && have_independent_switch_cases(
            graph,
            &*cx.local_data.borrow(),
            &case_bodies,
            break_part,
            &*cx.throw_states,
        )
    {
        let mut reaching: Vec<GraphPartRef> = Vec::new();
        if let Some(break_part_ref) = break_part
            && contains_part(&case_bodies, break_part_ref)
        {
            for entry in &case_bodies {
                if !Rc::ptr_eq(entry, break_part_ref)
                    && leads_to(LeadsToArgs {
                        local_data: &*cx.local_data.borrow(),
                        gr: graph,
                        code: code.as_ref(),
                        from: entry,
                        part: break_part_ref,
                        loops: cx.loops.as_slice(),
                        throw_states: &*cx.throw_states,
                        first_can_be_loop_continue: false,
                    })
                {
                    reaching.push(entry.clone());
                }
            }
        }
        cases_reaching_tail = Some(reaching);
    }
    sort_switch_case_bodies(
        graph,
        cx,
        &mut case_bodies,
        break_part,
        cases_reaching_tail.as_ref(),
        independent_cases,
    );
    (case_bodies, cases_reaching_tail)
}

/// Case assembly of [`handle_switch`].
pub(super) fn handle_switch_cases(
    case_commands: Vec<Vec<Stmt>>,
    case_values_map: &[ExprRef],
    values_mapping: &[i32],
    loop_id: i64,
) -> Vec<SwitchCase> {
    let mut cases: Vec<SwitchCase> = case_commands
        .into_iter()
        .enumerate()
        .map(|(case_index, body)| {
            let values: Vec<ExprRef> = case_values_map
                .iter()
                .zip(values_mapping)
                .filter(|(_, mapped)| **mapped == i32::try_from(case_index).unwrap_or(-1))
                .map(|(value, _)| value.clone())
                .collect();
            SwitchCase { values, body }
        })
        .collect();
    fix_switch_end(&mut cases, loop_id);
    cases
}

/// Arguments for [`handle_switch_print_cases`].
pub(super) struct HandleSwitchPrintArgs<
    'a1,
    'a2,
    'a3,
    'a4,
    'a5,
    'a6,
    'a7,
    'a8,
    'a9,
    'a10,
    'a11,
    'a12,
    'a13,
> {
    pub(super) graph: &'a1 mut GraphContext,
    pub(super) cx: &'a3 mut PrintCx<'a2>,
    pub(super) case_body_parts: &'a4 [GraphPartRef],
    pub(super) case_bodies: &'a5 [GraphPartRef],
    pub(super) break_part: Option<&'a6 GraphPartRef>,
    pub(super) cases_reaching_tail: Option<&'a7 Vec<GraphPartRef>>,
    pub(super) independent_cases: bool,
    pub(super) stop_part: &'a8 [GraphPartRef],
    pub(super) stop_part_kind: &'a9 [StopPartKind],
    pub(super) stack: &'a10 mut TranslateStack,
    pub(super) current_loop: &'a11 LoopRef,
    pub(super) local_line_start: &'a12 Option<SourceId>,
    pub(super) next: &'a13 Option<GraphPartRef>,
}

/// Printed-cases bundle of [`handle_switch_print_cases`].
pub(super) struct HandleSwitchPrinted {
    pub(super) values_mapping: Vec<i32>,
    pub(super) case_commands: Vec<Vec<Stmt>>,
    pub(super) ti: Option<Stmt>,
}

/// Case printing of [`super::handle_switch::handle_switch`].
pub(super) fn handle_switch_print_cases(
    args: HandleSwitchPrintArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> HandleSwitchPrinted {
    let HandleSwitchPrintArgs {
        graph,
        cx,
        case_body_parts,
        case_bodies,
        break_part,
        cases_reaching_tail,
        independent_cases,
        stop_part,
        stop_part_kind,
        stack,
        current_loop,
        local_line_start,
        next,
    } = args;
    let mut values_mapping: Vec<i32> = Vec::new();
    for cur in case_body_parts {
        let mapped = case_bodies
            .iter()
            .position(|known| part_eq(known, cur))
            .unwrap_or(0);
        values_mapping.push(i32::try_from(mapped).unwrap_or(i32::MAX));
    }
    let mut case_commands = print_switch_case_commands(PrintSwitchCaseCommandsArgs {
        graph,
        cx,
        case_bodies,
        break_part,
        cases_reaching_tail,
        independent_cases,
        stop_part,
        stop_part_kind,
        stack,
        current_loop,
        local_line_start: local_line_start.as_ref(),
    });
    merge_single_break_case_runs(&mut case_commands, current_loop.borrow().id);
    let switch_cases: Vec<GraphPartRef> = values_mapping
        .iter()
        .filter_map(|index| {
            usize::try_from(*index)
                .ok()
                .and_then(|idx| case_bodies.get(idx).cloned())
        })
        .collect();
    {
        let mut local_borrowed = cx.local_data.borrow_mut();
        local_borrowed.add_switch_case(switch_cases);
        local_borrowed.add_switch_break(break_part.cloned());
    }
    current_loop.borrow_mut().phase = 2;
    let ti = next.as_ref().and_then(|next_part| {
        check_loop(
            graph,
            &[],
            next_part,
            stop_part,
            cx.loops.as_slice(),
            &*cx.throw_states,
        )
    });
    HandleSwitchPrinted {
        values_mapping,
        case_commands,
        ti,
    }
}
