// SPDX-License-Identifier: LGPL-3.0-or-later
//! Switch case ordering and per-case printing of
//! `handleSwitch` (split of `Graph.java`).

use crate::graph::graph::print_stack_ref::PrintGraphArgs;
use crate::graph::graph_part::reachability::LeadsToArgs;
use std::rc::Rc;

use super::hooks_dispatch::check_part;
use super::hooks_dispatch::prepare_branch_local_data;
use super::print_stack_ref::print_graph;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_switch::unique_parts;
use crate::graph::graph::print_state::{PrintCx, is_exit_stmt};
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::Stmt;
use crate::ir::print_arena::sl_take_items;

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
                if switch_case_leads_to(SwitchCaseLeadsToArgs {
                    graph,
                    local_data: &*cx.local_data.borrow(),
                    from: &b2,
                    to: &b,
                    shared_tail: break_part,
                    cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                    loops: cx.loops.as_slice(),
                    throw_states: &*cx.throw_states,
                }) {
                    if switch_case_leads_to(SwitchCaseLeadsToArgs {
                        graph,
                        local_data: &*cx.local_data.borrow(),
                        from: &b,
                        to: &b2,
                        shared_tail: break_part,
                        cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                        loops: cx.loops.as_slice(),
                        throw_states: &*cx.throw_states,
                    }) {
                        continue;
                    }
                    case_bodies.remove(j);
                    case_bodies.insert(i, b2);
                    advance = false;
                    break 'inner;
                } else if j > i + 1
                    && switch_case_leads_to(SwitchCaseLeadsToArgs {
                        graph,
                        local_data: &*cx.local_data.borrow(),
                        from: &b,
                        to: &b2,
                        shared_tail: break_part,
                        cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                        loops: cx.loops.as_slice(),
                        throw_states: &*cx.throw_states,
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

/// Arguments for [`print_switch_case_commands`].
pub(crate) struct PrintSwitchCaseCommandsArgs<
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
> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub case_bodies: &'a4 [GraphPartRef],
    pub break_part: Option<&'a5 GraphPartRef>,
    pub cases_reaching_tail: Option<&'a6 Vec<GraphPartRef>>,
    pub independent_cases: bool,
    pub stop_part: &'a7 [GraphPartRef],
    pub stop_part_kind: &'a8 [StopPartKind],
    pub stack: &'a9 mut TranslateStack,
    pub current_loop: &'a10 LoopRef,
    pub local_line_start: Option<&'a11 SourceId>,
}

pub(crate) fn print_switch_case_commands(
    args: PrintSwitchCaseCommandsArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Vec<Vec<Stmt>> {
    let PrintSwitchCaseCommandsArgs {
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
        local_line_start,
    } = args;
    let _ = local_line_start;
    let mut case_commands: Vec<Vec<Stmt>> = Vec::new();
    for i in 0..case_bodies.len() {
        let mut will_have_break = false;
        if i + 1 < case_bodies.len()
            && (independent_cases
                || !switch_case_leads_to(SwitchCaseLeadsToArgs {
                    graph,
                    local_data: &*cx.local_data.borrow(),
                    from: &case_bodies[i].clone(),
                    to: &case_bodies[i + 1].clone(),
                    shared_tail: break_part,
                    cases_reaching_tail: cases_reaching_tail.map(Vec::as_slice),
                    loops: cx.loops.as_slice(),
                    throw_states: &*cx.throw_states,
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
        let commands_cell = print_graph(PrintGraphArgs {
            graph,
            cx: &mut branch_cx,
            stack: &mut sub_stack,
            parent: None,
            part: Some(case_bodies[i].clone()),
            stop_part: Some(stop2x),
            stop_part_kind: Some(kinds2x),
            ret: None,
            recursion_level: 0,
        });
        let mut items = sl_take_items(&commands_cell);
        // Java `handleSwitch`: `printGraph` has already
        // drained leftover stack values into the case
        // list (index-only stub bodies keep their
        // `PushItem`), the synthetic break appends after
        // them, and `finishBlock` then only splices the
        // output queue. Drain first to match: the flip's
        // `printGraph` stops without draining.
        {
            let ld = branch_cx.ir_ld();
            let dialect = branch_cx.dialect();
            sub_stack.finish_block_stmts(&mut items, true, &ld, dialect);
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
pub(crate) struct SwitchCaseLeadsToArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub graph: &'a1 mut GraphContext,
    pub local_data: &'a2 dyn BaseLocalData,
    pub from: &'a3 GraphPartRef,
    pub to: &'a4 GraphPartRef,
    pub shared_tail: Option<&'a5 GraphPartRef>,
    pub cases_reaching_tail: Option<&'a6 [GraphPartRef]>,
    pub loops: &'a7 [LoopRef],
    pub throw_states: &'a8 [ThrowState],
}

pub(crate) fn switch_case_leads_to(
    args: SwitchCaseLeadsToArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
) -> bool {
    let SwitchCaseLeadsToArgs {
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
    leads_to(LeadsToArgs {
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
