// SPDX-License-Identifier: LGPL-3.0-or-later
//! Hook dispatchers of the `Graph` loop walk (split
//! of `Graph.java`): when subclass hooks are
//! installed (`Graph::new_with_hooks`), calls route
//! to them (Java virtual dispatch); otherwise the
//! `base_*` bodies run. The big `check`-family
//! dispatchers live in `hooks_dispatch`.

use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::base_make_all_commands;
use crate::graph::base_make_all_commands_stmt;
use crate::graph::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::hooks::graph_hooks_base::base_can_handle_loop;
use crate::graph::hooks::graph_hooks_base::base_can_handle_visited;
use crate::graph::hooks::graph_hooks_base::base_can_use_precontinue;
use crate::graph::hooks::graph_hooks_base::base_get_if_expression;
use crate::graph::hooks::graph_hooks_base::base_is_part_return_only;
use crate::graph::ir::print_arena::StmtList;
use crate::graph::item_arena::ItemId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_branches::base_make_all_branch_commands_cmd;
use crate::graph::print::print_if_branch::base_handle_ternar;
use crate::graph::print::print_state::PrintCx;
use crate::graph::structure::translate::base_after_get_loops;
use crate::graph::structure::translate::base_before_get_loops;
use crate::graph::structure::translate::base_get_final_data;
use crate::graph::structure::translate::base_get_throw_states;
use crate::graph::structure::translate::base_is_part_empty;
use crate::graph::switches::handle_switch::base_get_independent_switch_case_tail;
use crate::graph::switches::process_switches::base_process_other;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

pub fn can_be_break_candidate(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
    throw_states: &[ThrowState],
) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.can_be_break_candidate(graph, local_data, part, throw_states),
        None => base_can_be_break_candidate(graph, local_data, part, throw_states),
    }
}

pub fn base_can_be_break_candidate(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _part: &GraphPartRef,
    _throw_states: &[ThrowState],
) -> bool {
    true
}

pub fn check_get_loops_part(_graph: &GraphContext, _part: &GraphPartRef) {}

#[must_use]
pub fn part_is_switch(graph: &GraphContext, part: &GraphPartRef) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.part_is_switch(graph, part),
        None => base_part_is_switch(graph, part),
    }
}

#[must_use]
pub fn base_part_is_switch(_graph: &GraphContext, _part: &GraphPartRef) -> bool {
    false
}

pub fn is_part_empty(graph: &GraphContext, part: &GraphPartRef) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.is_part_empty(graph, part),
        None => base_is_part_empty(graph, part),
    }
}

pub fn before_get_loops(
    graph: &mut GraphContext,
    local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    path: Option<&str>,
    all_parts: &[GraphPartRef],
    throw_states: &mut [ThrowState],
) {
    if let Some(hooks) = graph.hooks.clone() {
        hooks.before_get_loops(graph, local_data, path, all_parts, throw_states);
    } else {
        base_before_get_loops(graph, &*local_data.borrow(), path, all_parts, throw_states);
    }
}

pub fn after_get_loops(
    graph: &GraphContext,
    local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    path: Option<&str>,
    all_parts: &[GraphPartRef],
) {
    match &graph.hooks {
        Some(hooks) => hooks.after_get_loops(graph, local_data, path, all_parts),
        None => base_after_get_loops(graph, &*local_data.borrow(), path, all_parts),
    }
}

pub fn can_handle_visited(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.can_handle_visited(graph, local_data, part),
        None => base_can_handle_visited(graph, local_data, part),
    }
}

pub fn is_part_return_only(graph: &GraphContext, part: &GraphPartRef) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.is_part_return_only(graph, part),
        None => base_is_part_return_only(graph, part),
    }
}

pub fn can_use_precontinue(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    loop_: &LoopRef,
) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.can_use_precontinue(graph, local_data, loop_),
        None => base_can_use_precontinue(graph, local_data, loop_),
    }
}

pub fn can_handle_loop(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.can_handle_loop(graph, local_data, part, loops, throw_states),
        None => base_can_handle_loop(graph, local_data, part, loops, throw_states),
    }
}

pub fn process_other(
    graph: &mut GraphContext,
    list: &mut Vec<crate::graph::ir::Stmt>,
    last_loop_id: i64,
) {
    if let Some(hooks) = graph.hooks.clone() {
        hooks.process_other(graph, list, last_loop_id);
    } else {
        base_process_other(graph, list, last_loop_id);
    }
}

pub fn get_final_data(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    loops: Vec<LoopRef>,
    throw_states: &[ThrowState],
) -> FinalProcessLocalData {
    match &graph.hooks {
        Some(hooks) => hooks.get_final_data(graph, local_data, loops, throw_states),
        None => base_get_final_data(graph, local_data, loops, throw_states),
    }
}

pub fn get_throw_states(
    graph: &mut GraphContext,
    local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    all_parts: &[GraphPartRef],
) -> Vec<ThrowState> {
    if let Some(hooks) = graph.hooks.clone() {
        hooks.get_throw_states(graph, local_data, all_parts)
    } else {
        base_get_throw_states(graph, &*local_data.borrow(), all_parts)
    }
}

pub fn get_independent_switch_case_tail(
    graph: &GraphContext,
    cases: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> Option<GraphPartRef> {
    match &graph.hooks {
        Some(hooks) => hooks.get_independent_switch_case_tail(graph, cases, loops, throw_states),
        None => base_get_independent_switch_case_tail(graph, cases, loops, throw_states),
    }
}

pub fn get_if_expression(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<crate::graph::ir::Stmt>,
) -> Option<crate::graph::ir::ExprRef> {
    match &graph.hooks {
        Some(hooks) => hooks.get_if_expression(graph, local_data, stack, output),
        None => base_get_if_expression(graph, local_data, stack, output),
    }
}

#[must_use]
pub fn handle_ternar(
    graph: &GraphContext,
    condition: crate::graph::ir::ExprRef,
    on_true: crate::graph::ir::ExprRef,
    on_false: crate::graph::ir::ExprRef,
) -> crate::graph::ir::ExprRef {
    match &graph.hooks {
        Some(hooks) => hooks.handle_ternar(graph, condition, on_true, on_false),
        None => base_handle_ternar(graph, &condition, on_true, on_false),
    }
}

pub fn make_all_commands(
    graph: &GraphContext,
    commands: &mut Vec<ItemId>,
    stack: &mut TranslateStack,
) {
    match &graph.hooks {
        Some(hooks) => hooks.make_all_commands(graph, commands, stack),
        None => base_make_all_commands(graph, commands, stack),
    }
}

pub fn make_all_commands_stmt(
    graph: &GraphContext,
    cx: &mut PrintCx<'_>,
    commands: &mut Vec<crate::graph::ir::Stmt>,
    stack: &mut TranslateStack,
) {
    match &graph.hooks {
        Some(hooks) => hooks.make_all_commands_stmt(graph, cx, commands, stack),
        None => base_make_all_commands_stmt(graph, cx, commands, stack),
    }
}

pub fn make_all_branch_commands_cmd(
    graph: &GraphContext,
    cx: &mut PrintCx<'_>,
    list: &StmtList,
    stack: &mut TranslateStack,
    branches_leave_values: bool,
) {
    match &graph.hooks {
        Some(hooks) => {
            hooks.make_all_branch_commands_cmd(graph, cx, list, stack, branches_leave_values);
        }
        None => {
            base_make_all_branch_commands_cmd(graph, cx, list, stack, branches_leave_values);
        }
    }
}

pub(crate) fn clear_loops(loops: &[LoopRef]) {
    for loop_ref in loops {
        loop_ref.borrow_mut().phase = 0;
    }
}

pub(crate) fn clear_throw_states(throw_states: &mut [ThrowState]) {
    for ts in throw_states.iter_mut() {
        ts.state = 0;
    }
}
