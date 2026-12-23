// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family hook dispatchers of `Graph`
//! (split of `hooks.rs`): subclass hooks first,
//! `base_*` bodies otherwise.

use crate::graph::hooks::graph_hooks_base::BaseCheckInputs;
use crate::graph::hooks::graph_hooks_base::BaseCheckPartOutputInputs;
use crate::graph::hooks::graph_hooks_base::BaseCheckPartWithOutputInputs;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_backup_walked_local_data;
use crate::graph::base_check_graph;
use crate::graph::base_check_ip;
use crate::graph::base_check_part;
use crate::graph::base_get_next_parts;
use crate::graph::base_get_sub_graphs;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::base_prepare_branch_local_data;
use crate::graph::base_restore_walked_local_data;
use crate::graph::finalize::final_process::base_final_process_stack;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::hooks::graph_hooks_base::base_check;
use crate::graph::hooks::graph_hooks_base::base_check_part_output;
use crate::graph::hooks::graph_hooks_base::base_check_part_with_output;
use crate::graph::hooks::graph_hooks_base::base_get_short_circuit_right_side;
use crate::graph::hooks::graph_hooks_base::base_has_shared_operand_stack;
use crate::graph::hooks::graph_hooks_base::base_prepare_short_circuit_condition;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_state::PrintCx;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::structure::translate::base_prepare_second_pass;
use crate::graph::structure::translate_part::base_check_loop;
use crate::graph::switches::process_switches::base_supports_labeled_breaks_and_continues;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

pub fn prepare_short_circuit_condition(
    graph: &GraphContext,
    condition: crate::graph::ir::ExprRef,
    output: &mut Vec<crate::graph::ir::Stmt>,
    stack: &mut TranslateStack,
) -> crate::graph::ir::ExprRef {
    match &graph.hooks {
        Some(hooks) => hooks.prepare_short_circuit_condition(graph, condition, output, stack),
        None => base_prepare_short_circuit_condition(graph, condition, output, stack),
    }
}

#[must_use]
pub fn has_shared_operand_stack(graph: &GraphContext) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.has_shared_operand_stack(graph),
        None => base_has_shared_operand_stack(graph),
    }
}

#[must_use]
pub fn supports_labeled_breaks_and_continues(graph: &GraphContext) -> bool {
    match &graph.hooks {
        Some(hooks) => hooks.supports_labeled_breaks_and_continues(graph),
        None => base_supports_labeled_breaks_and_continues(graph),
    }
}

#[must_use]
pub fn check_ip(graph: &GraphContext, ip: i32) -> i32 {
    match &graph.hooks {
        Some(hooks) => hooks.check_ip(graph, ip),
        None => base_check_ip(graph, ip),
    }
}

pub fn prepare_second_pass(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[crate::graph::ir::Stmt],
) -> Option<SecondPassData> {
    if let Some(hooks) = graph.hooks.clone() {
        return hooks.prepare_second_pass(graph, local_data, loops, throw_states, list);
    }
    base_prepare_second_pass(graph, local_data, loops, throw_states, list)
}

pub fn final_process_stack(
    graph: &mut GraphContext,
    stack: &mut TranslateStack,
    output: &mut Vec<crate::graph::ir::Stmt>,
    path: Option<&str>,
) {
    if let Some(hooks) = graph.hooks.clone() {
        hooks.final_process_stack(graph, stack, output, path);
    } else {
        base_final_process_stack(graph, stack, output, path);
    }
}

#[must_use]
pub fn get_sub_graphs(graph: &GraphContext) -> Vec<(String, GraphContext)> {
    match &graph.hooks {
        Some(hooks) => hooks.get_sub_graphs(graph),
        None => base_get_sub_graphs(graph),
    }
}

pub fn check_part(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    prev: Option<&GraphPartRef>,
    part: &GraphPartRef,
) -> Option<GraphPartRef> {
    match &graph.hooks {
        Some(hooks) => hooks.check_part(graph, local_data, prev, part),
        None => base_check_part(graph, local_data, prev, part),
    }
}

pub fn check_graph(graph: &GraphContext, all_blocks: &[GraphPartRef]) {
    match &graph.hooks {
        Some(hooks) => hooks.check_graph(graph, all_blocks),
        None => base_check_graph(graph, all_blocks),
    }
}

#[must_use]
pub fn get_next_parts(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
) -> Vec<GraphPartRef> {
    match &graph.hooks {
        Some(hooks) => hooks.get_next_parts(graph, local_data, part),
        None => base_get_next_parts(graph, local_data, part),
    }
}

pub fn prepare_branch_local_data(
    graph: &GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
) -> Rc<RefCell<dyn BaseLocalData>> {
    match &graph.hooks {
        Some(hooks) => hooks.prepare_branch_local_data(graph, local_data),
        None => base_prepare_branch_local_data(graph, local_data),
    }
}

#[must_use]
pub fn backup_walked_local_data(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
) -> Option<Box<dyn Any>> {
    match &graph.hooks {
        Some(hooks) => hooks.backup_walked_local_data(graph, local_data),
        None => base_backup_walked_local_data(graph, local_data),
    }
}

pub fn restore_walked_local_data(
    graph: &GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    backup: Option<Box<dyn Any>>,
) {
    match &graph.hooks {
        Some(hooks) => hooks.restore_walked_local_data(graph, local_data, backup),
        None => base_restore_walked_local_data(graph, local_data, backup),
    }
}

#[must_use]
pub fn get_short_circuit_right_side(
    graph: &GraphContext,
    commands: &[crate::graph::ir::Stmt],
) -> Option<crate::graph::ir::ExprRef> {
    match &graph.hooks {
        Some(hooks) => hooks.get_short_circuit_right_side(graph, commands),
        None => base_get_short_circuit_right_side(graph, commands),
    }
}

#[must_use]
pub fn check(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &BaseCheckInputs<'_>,
) -> Option<Vec<crate::graph::ir::Stmt>> {
    if let Some(hooks) = graph.hooks.clone() {
        return hooks.check(graph, cx, stack, inputs);
    }
    base_check(graph, cx, stack, inputs)
}

#[must_use]
pub fn check_part_output(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &BaseCheckPartOutputInputs<'_>,
) -> bool {
    if let Some(hooks) = graph.hooks.clone() {
        hooks.check_part_output(graph, cx, stack, inputs)
    } else {
        base_check_part_output(graph, cx, stack, inputs)
    }
}

#[must_use]
pub fn check_part_with_output(
    graph: &GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    inputs: &BaseCheckPartWithOutputInputs<'_>,
) -> Option<GraphPartRef> {
    match &graph.hooks {
        Some(hooks) => hooks.check_part_with_output(graph, cx, stack, inputs),
        None => base_check_part_with_output(graph, cx, stack, inputs),
    }
}

pub fn check_loop(
    graph: &GraphContext,
    output: &[crate::graph::ir::Stmt],
    part: &GraphPartRef,
    stop_part: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> Option<crate::graph::ir::Stmt> {
    match &graph.hooks {
        Some(hooks) => hooks.check_loop(graph, output, part, stop_part, loops, throw_states),
        None => base_check_loop(graph, output, part, stop_part, loops, throw_states),
    }
}
