// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family hook dispatchers of `Graph`
//! (split of `hooks.rs`): subclass hooks first,
//! `base_*` bodies otherwise.

use crate::graph::graph::print_helpers::BaseCheckArgs;
use crate::graph::graph::print_helpers::BaseCheckPartOutputArgs;
use crate::graph::graph::print_helpers::BaseCheckPartWithOutputArgs;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use super::base_backup_walked_local_data;
use super::base_check_graph;
use super::base_check_ip;
use super::base_check_part;
use super::base_get_next_parts;
use super::base_get_sub_graphs;
use super::base_prepare_branch_local_data;
use super::base_restore_walked_local_data;
use super::final_process::base_final_process_stack;
use super::print_helpers::base_check;
use super::print_helpers::base_check_part_output;
use super::print_helpers::base_check_part_with_output;
use super::print_helpers::base_get_short_circuit_right_side;
use super::print_helpers::base_has_shared_operand_stack;
use super::print_helpers::base_prepare_short_circuit_condition;
use super::process_switches::base_supports_labeled_breaks_and_continues;
use super::translate::base_prepare_second_pass;
use super::translate_part::base_check_loop;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;

pub fn prepare_short_circuit_condition(
    graph: &GraphContext,
    condition: crate::ir::ExprRef,
    output: &mut Vec<crate::ir::Stmt>,
    stack: &mut TranslateStack,
) -> crate::ir::ExprRef {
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
    list: &[crate::ir::Stmt],
) -> Option<SecondPassData> {
    if let Some(hooks) = graph.hooks.clone() {
        return hooks.prepare_second_pass(graph, local_data, loops, throw_states, list);
    }
    base_prepare_second_pass(graph, local_data, loops, throw_states, list)
}

pub fn final_process_stack(
    graph: &mut GraphContext,
    stack: &mut TranslateStack,
    output: &mut Vec<crate::ir::Stmt>,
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
    commands: &[crate::ir::Stmt],
) -> Option<crate::ir::ExprRef> {
    match &graph.hooks {
        Some(hooks) => hooks.get_short_circuit_right_side(graph, commands),
        None => base_get_short_circuit_right_side(graph, commands),
    }
}

/// Arguments for [`check`].
pub struct CheckArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub code: &'a5 Rc<dyn GraphSource>,
    pub stack: &'a6 mut TranslateStack,
    pub parent: Option<&'a7 GraphPartRef>,
    pub part: &'a8 GraphPartRef,
    pub stop_part: &'a9 [GraphPartRef],
    pub stop_part_kind: &'a10 [StopPartKind],
    pub output: &'a11 StmtList,
    pub current_loop: Option<&'a12 LoopRef>,
}

#[must_use]
pub fn check(
    args: CheckArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Option<Vec<crate::ir::Stmt>> {
    let CheckArgs {
        graph,
        cx,
        current_ret,
        code,
        stack,
        parent,
        part,
        stop_part,
        stop_part_kind,
        output,
        current_loop,
    } = args;
    if let Some(hooks) = graph.hooks.clone() {
        return hooks.check(BaseCheckArgs {
            graph,
            cx,
            current_ret,
            code,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            output,
            current_loop,
        });
    }
    base_check(BaseCheckArgs {
        graph,
        cx,
        current_ret,
        code,
        stack,
        parent,
        part,
        stop_part,
        stop_part_kind,
        output,
        current_loop,
    })
}

/// Arguments for [`check_part_output`].
pub struct CheckPartOutputArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub parent: Option<&'a6 GraphPartRef>,
    pub part: &'a7 GraphPartRef,
    pub stop_part: &'a8 [GraphPartRef],
    pub stop_part_kind: &'a9 [StopPartKind],
    pub current_loop: Option<&'a10 LoopRef>,
    pub recursion_level: i32,
}

#[must_use]
pub fn check_part_output(
    args: CheckPartOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> bool {
    let CheckPartOutputArgs {
        graph,
        cx,
        current_ret,
        stack,
        parent,
        part,
        stop_part,
        stop_part_kind,
        current_loop,
        recursion_level,
    } = args;
    if let Some(hooks) = graph.hooks.clone() {
        hooks.check_part_output(BaseCheckPartOutputArgs {
            graph,
            cx,
            current_ret,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop,
            recursion_level,
        })
    } else {
        base_check_part_output(BaseCheckPartOutputArgs {
            graph,
            cx,
            current_ret,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop,
            recursion_level,
        })
    }
}

/// Arguments for [`check_part_with_output`].
pub struct CheckPartWithOutputArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9> {
    pub graph: &'a1 GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub output: &'a4 StmtList,
    pub stack: &'a5 mut TranslateStack,
    pub local_data: &'a6 Rc<RefCell<dyn BaseLocalData>>,
    pub prev: Option<&'a7 GraphPartRef>,
    pub part: &'a8 GraphPartRef,
    pub all_parts: &'a9 [GraphPartRef],
}

#[must_use]
pub fn check_part_with_output(
    args: CheckPartWithOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> Option<GraphPartRef> {
    let CheckPartWithOutputArgs {
        graph,
        cx,
        output,
        stack,
        local_data,
        prev,
        part,
        all_parts,
    } = args;
    match &graph.hooks {
        Some(hooks) => hooks.check_part_with_output(BaseCheckPartWithOutputArgs {
            graph,
            cx,
            output,
            stack,
            local_data,
            prev,
            part,
            all_parts,
        }),
        None => base_check_part_with_output(BaseCheckPartWithOutputArgs {
            graph,
            cx,
            output,
            stack,
            local_data,
            prev,
            part,
            all_parts,
        }),
    }
}

pub fn check_loop(
    graph: &GraphContext,
    output: &[crate::ir::Stmt],
    part: &GraphPartRef,
    stop_part: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> Option<crate::ir::Stmt> {
    match &graph.hooks {
        Some(hooks) => hooks.check_loop(graph, output, part, stop_part, loops, throw_states),
        None => base_check_loop(graph, output, part, stop_part, loops, throw_states),
    }
}
