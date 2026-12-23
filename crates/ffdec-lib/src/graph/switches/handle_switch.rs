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

use crate::graph::graph_part::reachability::LeadsToInputs;
use std::rc::Rc;

use super::handle_switch_parts::{
    HandleSwitchPrintInputs, HandleSwitchPrinted, handle_switch_break_part,
    handle_switch_case_bodies_order, handle_switch_cases, handle_switch_print_cases,
};
use crate::graph::GraphContext;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::hooks::loop_hooks::get_independent_switch_case_tail;
use crate::graph::ir::{Expr, ExprKind, ExprRef, Stmt};
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::Loop;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_state::PrintCx;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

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
    let local_line_start = cx.inputs.local_data.borrow().line_start_instruction();
    let mut case_body_parts = case_body_parts_in.to_vec();
    let mut case_values_map: Vec<ExprRef> = case_values_map.to_vec();
    let mut all_case_bodies = case_body_parts.clone();
    all_case_bodies.push(default_part.clone());
    let mut terminal_cases = cx.inputs.throw_states.is_empty();
    if terminal_cases {
        for case_part in &all_case_bodies {
            let identity = check_part(graph, &*cx.inputs.local_data.borrow(), None, case_part)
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
        cx.output.loops.as_slice(),
        &*cx.inputs.throw_states,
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
            if leads_to(LeadsToInputs {
                local_data: &*cx.inputs.local_data.borrow(),
                gr: graph,
                code: code.as_ref(),
                from: &case_body_parts[i],
                part: default_part,
                loops: cx.output.loops.as_slice(),
                throw_states: &*cx.inputs.throw_states,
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
            if leads_to(LeadsToInputs {
                local_data: &*cx.inputs.local_data.borrow(),
                gr: graph,
                code: code.as_ref(),
                from: default_part,
                part: &case_body_parts[i],
                loops: cx.output.loops.as_slice(),
                throw_states: &*cx.inputs.throw_states,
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

/// Read-only inputs of [`handle_switch`].
pub struct SwitchInputs<'a> {
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub case_values_map: &'a [ExprRef],
    pub default_part: &'a GraphPartRef,
    pub case_body_parts_in: &'a [GraphPartRef],
    pub recursion_level: i32,
}

#[must_use]
pub fn handle_switch(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    switched_object: ExprRef,
    stack: &mut TranslateStack,
    inputs: &SwitchInputs<'_>,
) -> (Stmt, Option<GraphPartRef>, Option<Stmt>) {
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let case_values_map = inputs.case_values_map;
    let default_part = inputs.default_part;
    let case_body_parts_in = inputs.case_body_parts_in;
    let recursion_level = inputs.recursion_level;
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
    let break_part = handle_switch_break_part(
        graph,
        cx,
        &case_body_parts,
        &case_entries,
        independent_case_tail.as_ref(),
        terminal_cases,
    );
    let next = break_part.clone();
    let current_loop = Loop::new(
        i64::try_from(cx.output.loops.len()).unwrap_or(i64::MAX),
        None,
        next.clone(),
    );
    current_loop.borrow_mut().phase = 1;
    cx.output.loops.push(current_loop.clone());
    let (case_bodies, cases_reaching_tail) = handle_switch_case_bodies_order(
        graph,
        cx,
        &code,
        &case_body_parts,
        break_part.as_ref(),
        independent_cases,
    );
    let HandleSwitchPrinted {
        values_mapping,
        case_commands,
        ti,
    } = handle_switch_print_cases(
        &mut *graph,
        &mut *cx,
        &mut *stack,
        local_line_start,
        next.as_ref(),
        &HandleSwitchPrintInputs {
            case_body_parts: &case_body_parts,
            case_bodies: &case_bodies,
            break_part: break_part.as_ref(),
            cases_reaching_tail: cases_reaching_tail.as_ref(),
            independent_cases,
            stop_part,
            stop_part_kind,
            current_loop: &current_loop,
        },
    );
    let loop_id = current_loop.borrow().id;
    let cases = handle_switch_cases(case_commands, &case_values_map, &values_mapping, loop_id);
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
