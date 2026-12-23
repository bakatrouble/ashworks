// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch case ordering and per-case printing of
//! `handleSwitch` (split of `Graph.java`).

use crate::graph::graph_part::reachability::LeadsToInputs;
use crate::graph::print::print_stack_ref::PrintGraphInputs;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::hooks::hooks_dispatch::prepare_branch_local_data;
use crate::graph::ir::Stmt;
use crate::graph::ir::print_arena::sl_take_items;
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_stack_ref::print_graph;
use crate::graph::print::print_state::{PrintCx, PrintInputs, PrintOutput, is_exit_stmt};
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::switches::handle_switch::unique_parts;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use std::cell::RefCell;

pub(crate) fn sort_switch_case_bodies(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    case_bodies: &mut Vec<GraphPartRef>,
    break_part: Option<&GraphPartRef>,
    cases_reaching_tail: Option<&Vec<GraphPartRef>>,
    independent_cases: bool,
) {
    // Sort bodies by leadsTo (Java loopi phase).
    if !independent_cases {
        let mut i = 0;
        while i < case_bodies.len() {
            let mut advance = true;
            'inner: for j in (i + 1)..case_bodies.len() {
                let b = case_bodies[i].clone();
                let b2 = case_bodies[j].clone();
                if switch_case_leads_to(SwitchCaseLeadsToInputs {
                    graph,
                    local_data: &*cx.inputs.local_data.borrow(),
                    from: &b2,
                    to: &b,
                    shared_tail: break_part,
                    cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                    loops: cx.output.loops.as_slice(),
                    throw_states: &*cx.inputs.throw_states,
                }) {
                    if switch_case_leads_to(SwitchCaseLeadsToInputs {
                        graph,
                        local_data: &*cx.inputs.local_data.borrow(),
                        from: &b,
                        to: &b2,
                        shared_tail: break_part,
                        cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                        loops: cx.output.loops.as_slice(),
                        throw_states: &*cx.inputs.throw_states,
                    }) {
                        continue;
                    }
                    case_bodies.remove(j);
                    case_bodies.insert(i, b2);
                    advance = false;
                    break 'inner;
                } else if j > i + 1
                    && switch_case_leads_to(SwitchCaseLeadsToInputs {
                        graph,
                        local_data: &*cx.inputs.local_data.borrow(),
                        from: &b,
                        to: &b2,
                        shared_tail: break_part,
                        cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                        loops: cx.output.loops.as_slice(),
                        throw_states: &*cx.inputs.throw_states,
                    })
                {
                    case_bodies.remove(j);
                    case_bodies.insert(i + 1, b2);
                    break 'inner;
                }
            }
            if advance {
                i += 1;
            }
        }
    }
}

/// Read-only inputs of [`print_switch_case_commands`].
pub(crate) struct PrintSwitchCaseCommandsInputs<'a> {
    pub case_bodies: &'a [GraphPartRef],
    pub break_part: Option<&'a GraphPartRef>,
    pub cases_reaching_tail: Option<&'a Vec<GraphPartRef>>,
    pub independent_cases: bool,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub current_loop: &'a LoopRef,
    pub local_line_start: Option<&'a SourceId>,
}

/// Branch print context sharing the parent's
/// output sinks and inputs, with branch-local
/// local data.
fn branch_cx<'a>(
    cx: &'a mut PrintCx<'_>,
    branch_data: &'a Rc<RefCell<dyn BaseLocalData>>,
) -> PrintCx<'a> {
    PrintCx {
        output: PrintOutput {
            found_gotos: &mut *cx.output.found_gotos,
            part_codes: &mut *cx.output.part_codes,
            part_code_pos: &mut *cx.output.part_code_pos,
            visited: &mut *cx.output.visited,
            loops: &mut *cx.output.loops,
        },
        inputs: PrintInputs {
            has_empty_stack_pops: cx.inputs.has_empty_stack_pops,
            local_data: branch_data,
            all_parts: cx.inputs.all_parts,
            throw_states: &mut *cx.inputs.throw_states,
            static_operation: cx.inputs.static_operation,
            path: cx.inputs.path,
        },
    }
}

pub(crate) fn print_switch_case_commands(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &PrintSwitchCaseCommandsInputs<'_>,
) -> Vec<Vec<Stmt>> {
    let case_bodies = inputs.case_bodies;
    let break_part = inputs.break_part;
    let cases_reaching_tail = inputs.cases_reaching_tail;
    let independent_cases = inputs.independent_cases;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let current_loop = inputs.current_loop;
    let local_line_start = inputs.local_line_start;
    let _ = local_line_start;
    let mut case_commands: Vec<Vec<Stmt>> = Vec::new();
    for i in 0..case_bodies.len() {
        let mut will_have_break = false;
        if i + 1 < case_bodies.len()
            && (independent_cases
                || !switch_case_leads_to(SwitchCaseLeadsToInputs {
                    graph,
                    local_data: &*cx.inputs.local_data.borrow(),
                    from: &case_bodies[i].clone(),
                    to: &case_bodies[i + 1].clone(),
                    shared_tail: break_part,
                    cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                    loops: cx.output.loops.as_slice(),
                    throw_states: &*cx.inputs.throw_states,
                }))
        {
            will_have_break = true;
        }
        let mut stop2x = stop_part.to_vec();
        let mut kinds2x = stop_part_kind.to_vec();
        if !independent_cases {
            for b in case_bodies {
                if !Rc::ptr_eq(b, &case_bodies[i]) {
                    stop2x.push(b.clone());
                    kinds2x.push(StopPartKind::Other);
                }
            }
        }
        if let Some(break_part_ref) = break_part {
            stop2x.push((*break_part_ref).clone());
            kinds2x.push(StopPartKind::Other);
        }
        let mut sub_stack = stack.clone();
        // Java uses the convenience printGraph overload here
        // (recursion level resets to 0) and passes
        // prepareBranchLocalData(localData) (Graph.java:6742),
        // so each case gets its own local scope stack copy.
        let branch_data = prepare_branch_local_data(graph, cx.inputs.local_data);
        let mut branch_cx = branch_cx(cx, &branch_data);
        let commands_cell = print_graph(
            graph,
            &mut branch_cx,
            &mut sub_stack,
            &PrintGraphInputs {
                parent: None,
                part: Some(case_bodies[i].clone()),
                stop_part: Some(stop2x),
                stop_part_kind: Some(kinds2x),
                ret: None,
                recursion_level: 0,
            },
        );
        let mut items = sl_take_items(&commands_cell);
        // Java `handleSwitch`: `printGraph` has already
        // drained leftover stack values into the case
        // list (index-only stub bodies keep their
        // `PushItem`), the synthetic break appends after
        // them, and `finishBlock` then only splices the
        // output queue. Drain first to match: the flip's
        // `printGraph` stops without draining.
        {
            let ld = branch_cx.inputs.ir_ld();
            let dialect = branch_cx.inputs.dialect();
            sub_stack.finish_block_stmts(&mut items, true, &ld.shared, &ld.state, dialect);
        }
        if will_have_break
            && !items.is_empty()
            && let Some(last) = items.last()
        {
            let last_is_control = matches!(
                last,
                Stmt::Continue { .. } | Stmt::Break { .. } | Stmt::Goto { .. } | Stmt::ScriptEnd(_)
            ) || is_exit_stmt(last);
            if !last_is_control {
                items.push(Stmt::Break {
                    label: None,
                    script_end_return: false,
                    loop_id: current_loop.borrow().id,
                });
            }
        }
        case_commands.push(items);
    }
    case_commands
}

pub(crate) fn merge_single_break_case_runs(case_commands: &mut [Vec<Stmt>], loop_id: i64) {
    // Merge single-break case runs (Java trailing phase).
    for i in 0..case_commands.len() {
        let single_break = case_commands[i].len() == 1
            && matches!(&case_commands[i][0], Stmt::Break { loop_id: id, .. } if *id == loop_id);
        if single_break {
            for j in (i + 1)..case_commands.len() {
                let next_single = case_commands[j].len() == 1
                    && matches!(&case_commands[j][0], Stmt::Break { loop_id: id, .. } if *id == loop_id);
                if next_single {
                    case_commands[j - 1].remove(0);
                } else {
                    break;
                }
            }
        }
    }
}

pub(crate) fn have_independent_switch_cases(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    cases: &[GraphPartRef],
    shared_tail: Option<&GraphPartRef>,
    throw_states: &[ThrowState],
) -> bool {
    if !throw_states.is_empty() {
        return false;
    }
    let mut entries = unique_parts(cases);
    if let Some(shared) = shared_tail
        && contains_part(&entries, shared)
        && !cases.iter().any(|entry| Rc::ptr_eq(entry, shared))
    {
        return false;
    }
    let mut visited: Vec<GraphPartRef> = entries.clone();
    let mut pending: Vec<GraphPartRef> = entries.clone();
    if let Some(shared) = shared_tail
        && let Some(pos) = entries.iter().position(|known| part_eq(known, shared))
    {
        entries.remove(pos);
    }
    while let Some(part) = pending.pop() {
        let checked = check_part(graph, local_data, None, &part);
        if !checked.is_some_and(|checked_part| Rc::ptr_eq(&checked_part, &part)) {
            return false;
        }
        for next in part.borrow().next_parts.clone() {
            if contains_part(&entries, &next) {
                return false;
            }
            if !contains_part(&visited, &next) {
                visited.push(next.clone());
                pending.push(next);
            }
        }
    }
    true
}

/// Arguments for [`switch_case_leads_to`].
pub(crate) struct SwitchCaseLeadsToInputs<'a> {
    pub graph: &'a mut GraphContext,
    pub local_data: &'a dyn BaseLocalData,
    pub from: &'a GraphPartRef,
    pub to: &'a GraphPartRef,
    pub shared_tail: Option<&'a GraphPartRef>,
    pub cases_reaching_tail: Option<&'a [GraphPartRef]>,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
}

pub(crate) fn switch_case_leads_to(args: SwitchCaseLeadsToInputs) -> bool {
    let SwitchCaseLeadsToInputs {
        graph,
        local_data,
        from,
        to,
        shared_tail,
        cases_reaching_tail,
        loops,
        throw_states,
    } = args;
    if let Some(reaching) = cases_reaching_tail {
        return shared_tail.is_some_and(|shared| Rc::ptr_eq(to, shared))
            && contains_part(reaching, from);
    }
    let Some(code) = graph.code.clone() else {
        return false;
    };
    leads_to(LeadsToInputs {
        local_data,
        gr: graph,
        code: code.as_ref(),
        from,
        part: to,
        loops,
        throw_states,
        first_can_be_loop_continue: false,
    })
}
