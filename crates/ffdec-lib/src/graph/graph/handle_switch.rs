// SPDX-License-Identifier: LGPL-3.0-or-later
//! `handleSwitch` of `Graph` (split of `Graph.java`):
//! per-case translation via `printGraph`, break-part
//! detection, and case-body ordering.
//!
//! Deviations: Java `Reference<GraphPart>`/`Reference<GraphTargetItem>`
//! out-params become return values; the convenience
//! `printGraph` overload resets recursion level to 0, as in
//! Java; a null break part is not appended to
//! `switchBreaks` (Rust list holds non-null parts).

use crate::graph::graph::handle_switch_cases::PrintSwitchCaseCommandsArgs;
use crate::graph::graph_part::reachability::LeadsToArgs;
use std::rc::Rc;

use super::common_part::get_most_common_part_inner;
use super::handle_switch_cases::have_independent_switch_cases;
use super::handle_switch_cases::merge_single_break_case_runs;
use super::handle_switch_cases::print_switch_case_commands;
use super::handle_switch_cases::sort_switch_case_bodies;
use super::hooks::get_independent_switch_case_tail;
use super::hooks::is_part_return_only;
use super::hooks_dispatch::check_loop;
use super::hooks_dispatch::check_part;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::Loop;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::process_switches::fix_switch_end;
use crate::ir::{Expr, ExprKind, ExprRef, Stmt, SwitchCase};

pub(crate) fn unique_parts(parts: &[GraphPartRef]) -> Vec<GraphPartRef> {
    let mut ret: Vec<GraphPartRef> = Vec::new();
    for part in parts {
        if !contains_part(&ret, part) {
            ret.push(part.clone());
        }
    }
    ret
}

pub fn base_get_independent_switch_case_tail(
    _graph: &GraphContext,
    _cases: &[GraphPartRef],
    _loops: &[LoopRef],
    _throw_states: &[ThrowState],
) -> Option<GraphPartRef> {
    None
}

struct SwitchSetup {
    code: Rc<dyn GraphSource>,
    local_line_start: Option<SourceId>,
    case_body_parts: Vec<GraphPartRef>,
    case_values_map: Vec<ExprRef>,
    independent_cases: bool,
    independent_case_tail: Option<GraphPartRef>,
    terminal_cases: bool,
}

fn phase_switch_setup(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    case_body_parts_in: &[GraphPartRef],
    case_values_map: &[ExprRef],
    default_part: &GraphPartRef,
) -> Option<SwitchSetup> {
    let code = graph.code.clone()?;
    let local_line_start = cx.local_data.borrow().line_start_instruction();
    let mut case_body_parts = case_body_parts_in.to_vec();
    let mut case_values_map: Vec<ExprRef> = case_values_map.to_vec();
    let mut all_case_bodies = case_body_parts.clone();
    all_case_bodies.push(default_part.clone());
    let mut terminal_cases = cx.throw_states.is_empty();
    if terminal_cases {
        for case_part in &all_case_bodies {
            let identity = check_part(graph, &*cx.local_data.borrow(), None, case_part)
                .is_some_and(|checked| Rc::ptr_eq(&checked, case_part));
            if !case_part.borrow().next_parts.is_empty() || !identity {
                terminal_cases = false;
                break;
            }
        }
    }
    let independent_case_tail = get_independent_switch_case_tail(
        graph,
        &all_case_bodies,
        cx.loops.as_slice(),
        &*cx.throw_states,
    );
    let independent_cases = terminal_cases || independent_case_tail.is_some();
    let mut has_default = case_values_map
        .iter()
        .any(|value| matches!(value.kind, ExprKind::Default));
    if !has_default {
        for i in (0..case_body_parts.len()).rev() {
            if Rc::ptr_eq(&case_body_parts[i], default_part) {
                case_values_map.insert(i + 1, Expr::new(ExprKind::Default));
                case_body_parts.insert(i + 1, default_part.clone());
                has_default = true;
                break;
            }
        }
    }
    if !has_default && !independent_cases {
        for i in (0..case_body_parts.len()).rev() {
            if leads_to(LeadsToArgs {
                local_data: &*cx.local_data.borrow(),
                gr: graph,
                code: code.as_ref(),
                from: &case_body_parts[i],
                part: default_part,
                loops: cx.loops.as_slice(),
                throw_states: &*cx.throw_states,
                first_can_be_loop_continue: false,
            }) {
                case_values_map.insert(i + 1, Expr::new(ExprKind::Default));
                case_body_parts.insert(i + 1, default_part.clone());
                has_default = true;
                break;
            }
        }
    }
    if !has_default && !independent_cases {
        for i in 0..case_body_parts.len() {
            if leads_to(LeadsToArgs {
                local_data: &*cx.local_data.borrow(),
                gr: graph,
                code: code.as_ref(),
                from: default_part,
                part: &case_body_parts[i],
                loops: cx.loops.as_slice(),
                throw_states: &*cx.throw_states,
                first_can_be_loop_continue: false,
            }) {
                case_values_map.insert(i, Expr::new(ExprKind::Default));
                case_body_parts.insert(i, default_part.clone());
                has_default = true;
                break;
            }
        }
    }
    if !has_default {
        case_values_map.push(Expr::new(ExprKind::Default));
        case_body_parts.push(default_part.clone());
    }
    Some(SwitchSetup {
        code,
        local_line_start,
        case_body_parts,
        case_values_map,
        independent_cases,
        independent_case_tail,
        terminal_cases,
    })
}

/// Arguments for [`handle_switch`].
pub struct HandleSwitchArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub switched_object: ExprRef,
    pub stack: &'a4 mut TranslateStack,
    pub stop_part: &'a5 [GraphPartRef],
    pub stop_part_kind: &'a6 [StopPartKind],
    pub case_values_map: &'a7 [ExprRef],
    pub default_part: &'a8 GraphPartRef,
    pub case_body_parts_in: &'a9 [GraphPartRef],
    pub recursion_level: i32,
}

#[expect(
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
#[must_use]
pub fn handle_switch(
    args: HandleSwitchArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> (Stmt, Option<GraphPartRef>, Option<Stmt>) {
    let HandleSwitchArgs {
        graph,
        cx,
        switched_object,
        stack,
        stop_part,
        stop_part_kind,
        case_values_map,
        default_part,
        case_body_parts_in,
        recursion_level,
    } = args;
    let Some(setup) =
        phase_switch_setup(graph, cx, case_body_parts_in, case_values_map, default_part)
    else {
        return (
            Stmt::Switch {
                scrutinee: switched_object,
                cases: Vec::new(),
                label: None,
                loop_id: 0,
                additional_default_position: -1,
                additional_default_values: Vec::new(),
            },
            None,
            None,
        );
    };
    let SwitchSetup {
        code,
        local_line_start,
        case_body_parts,
        case_values_map,
        independent_cases,
        independent_case_tail,
        terminal_cases,
    } = setup;
    let case_entries = unique_parts(&case_body_parts);
    let mut break_part = if let Some(tail) = &independent_case_tail {
        Some(tail.clone())
    } else if terminal_cases {
        None
    } else {
        get_most_common_part_inner(
            graph,
            &*cx.local_data.borrow(),
            &case_body_parts,
            cx.loops.as_slice(),
            &*cx.throw_states,
            &case_entries,
        )
    };
    if let Some(break_candidate) = &break_part
        && is_part_return_only(graph, break_candidate)
    {
        let mut continuing_cases = unique_parts(&case_body_parts);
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
                &case_entries,
            )
        {
            break_part = Some(shared_tail);
        }
    }
    let next = break_part.clone();
    let current_loop = Loop::new(
        i64::try_from(cx.loops.len()).unwrap_or(i64::MAX),
        None,
        next.clone(),
    );
    current_loop.borrow_mut().phase = 1;
    cx.loops.push(current_loop.clone());
    let mut case_bodies = unique_parts(&case_body_parts);
    let mut cases_reaching_tail: Option<Vec<GraphPartRef>> = None;
    if !independent_cases
        && case_bodies.len() > 1
        && have_independent_switch_cases(
            graph,
            &*cx.local_data.borrow(),
            &case_bodies,
            break_part.as_ref(),
            &*cx.throw_states,
        )
    {
        let mut reaching: Vec<GraphPartRef> = Vec::new();
        if let Some(break_part_ref) = &break_part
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
        break_part.as_ref(),
        cases_reaching_tail.as_ref(),
        independent_cases,
    );
    let mut values_mapping: Vec<i32> = Vec::new();
    for cur in &case_body_parts {
        let mapped = case_bodies
            .iter()
            .position(|known| part_eq(known, cur))
            .unwrap_or(0);
        values_mapping.push(i32::try_from(mapped).unwrap_or(i32::MAX));
    }
    let mut case_commands = print_switch_case_commands(PrintSwitchCaseCommandsArgs {
        graph,
        cx,
        case_bodies: &case_bodies,
        break_part: break_part.as_ref(),
        cases_reaching_tail: cases_reaching_tail.as_ref(),
        independent_cases,
        stop_part,
        stop_part_kind,
        stack,
        current_loop: &current_loop,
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
        local_borrowed.add_switch_break(break_part.clone());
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
    let loop_id = current_loop.borrow().id;
    let mut cases: Vec<SwitchCase> = case_commands
        .into_iter()
        .enumerate()
        .map(|(case_index, body)| {
            let values: Vec<ExprRef> = case_values_map
                .iter()
                .zip(&values_mapping)
                .filter(|(_, mapped)| **mapped == i32::try_from(case_index).unwrap_or(-1))
                .map(|(value, _)| value.clone())
                .collect();
            SwitchCase { values, body }
        })
        .collect();
    fix_switch_end(&mut cases, loop_id);
    let ret = Stmt::Switch {
        scrutinee: switched_object,
        cases,
        label: None,
        loop_id,
        additional_default_position: -1,
        additional_default_values: Vec::new(),
    };
    let _ = recursion_level;
    (ret, next, ti)
}
