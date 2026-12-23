// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.Graph`:
//! translation driver, split into part-files (see file map).

pub mod change_breaks;
pub mod closure_plumbing;
pub mod cmd_list;
pub mod common_part;
pub mod common_part_filtering;
pub mod continue_search;
pub mod effective_context;
pub mod eliminate_breaks;
pub mod final_process;
pub mod finalize;
pub mod finalize_phases;
pub mod fix_switch_end;
pub mod form_if;
pub mod get_loops;
mod get_loops_branches;
pub mod get_loops_try;
pub mod graph_hooks_base;
pub mod graph_part_bitset;
pub mod graph_to_string;
pub mod graphreach_memo;
pub mod handle_loop;
pub mod handle_loop_transform;
pub mod handle_switch;
pub mod handle_switch_cases;
pub mod handle_switch_parts;
pub mod hooks;
pub mod hooks_dispatch;
pub mod hooks_trait;
pub mod hooks_trait_check;
pub mod if_branch_printing;
pub mod loop_local_data;
pub mod loop_precontinue;
pub mod loop_walk_inputs;
pub mod loop_writeback;
pub mod make_all_stack;
pub mod make_graph;
pub mod pops_temporaries;
pub mod populate;
pub mod print_branch_finish;
pub mod print_branches;
pub mod print_branches_detect;
pub mod print_graph;
pub mod print_if_branch;
pub mod print_if_setup;
pub mod print_inputs;
pub mod print_loop_boundary;
pub mod print_loop_header;
pub mod print_stack_ref;
pub mod print_state;
pub mod print_stmt_connected;
pub mod print_stop_visited;
pub mod print_switch_branch;
pub mod print_translate;
pub mod process_ifs;
pub mod process_one_if;
pub mod process_one_if_phases;
pub mod process_one_switch;
pub mod process_switches;
pub mod reachability;
pub mod reachability_cache;
pub mod reachability_closure;
pub mod reachability_closure_answer;
pub mod reachability_closure_dp;
pub mod reachability_plumbing;
pub mod reachability_state;
pub mod reachable_walk;
pub mod reachable_walk_phases;
pub mod restructure_while;
pub mod script_end;
pub mod translate;
pub mod translate_part;

use std::rc::Rc;

use self::make_graph::make_graph;
use self::reachability_plumbing::invalidate_reachability_cache;
use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_exception::GraphException;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::translate_stack::TranslateStack;

/// Max reachability cache rows per context (per-context
/// cap + word budget bound memory; results unchanged).
pub const MAX_REACHABILITY_CACHE_ROWS: usize = 1 << 12;
/// Max total cached reachability bitset words (~64 MiB).
pub const MAX_REACHABILITY_CACHE_WORDS: usize = 1 << 23;
/// Max reachability contexts (word budget bounds memory).
pub const MAX_REACHABILITY_CONTEXTS: usize = 1 << 14;

/// Plain-data translation context (inputs, outputs and
/// reachability caches; behavior lives in the free
/// functions of the part-files). Java `Graph`.
pub struct GraphContext {
    /// Graph entry points (Java `heads`, null until `init`).
    pub heads: Option<Vec<GraphPartRef>>,
    /// Graph target dialect (Java `dialect`).
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    /// Graph source code (Java `code`).
    pub code: Option<Rc<dyn GraphSource>>,
    /// Exceptions in the graph (Java `exceptions`).
    exceptions: Vec<GraphException>,
    /// Graph start IP (Java `startIp`).
    pub start_ip: i32,
    /// Do not process ifs (Java `doNotProcessIfs`).
    pub do_not_process_ifs: bool,
    /// Final-process data captured at the skip point
    /// (Java `getFinalData` result) for the IR boundary.
    pub captured_final_data: Option<FinalProcessLocalData>,
    /// Instruction positions targeted by unstructured jumps
    /// (Java `gotoTargetIps`).
    pub goto_target_ips: std::collections::HashSet<i32>,
    /// Subclass hook overrides (Java virtual dispatch to
    /// subclasses such as `AVM2Graph`); `None` = base
    /// `Graph` behavior via the `base_*` methods.
    pub hooks: Option<Rc<dyn hooks_trait::GraphHooks>>,

    /// Reachability/closure caches (see
    /// `reachability_state`).
    pub(crate) reach: reachability_state::ReachabilityState,
}

#[must_use]
pub fn new_graph_context(
    dialect: Option<Rc<dyn GraphTargetDialect>>,
    code: Option<Rc<dyn GraphSource>>,
    exceptions: Vec<GraphException>,
    start_ip: i32,
) -> GraphContext {
    GraphContext {
        heads: None,
        dialect,
        code,
        exceptions,
        start_ip,
        do_not_process_ifs: false,
        captured_final_data: None,
        goto_target_ips: std::collections::HashSet::new(),
        hooks: None,
        reach: reachability_state::ReachabilityState::new(),
    }
}

#[must_use]
pub fn new_graph_context_with_hooks(
    dialect: Option<Rc<dyn GraphTargetDialect>>,
    code: Option<Rc<dyn GraphSource>>,
    exceptions: Vec<GraphException>,
    start_ip: i32,
    hooks: Rc<dyn hooks_trait::GraphHooks>,
) -> GraphContext {
    let mut graph = new_graph_context(dialect, code, exceptions, start_ip);
    graph.hooks = Some(hooks);
    graph
}

#[must_use]
pub fn get_graph_code(graph: &GraphContext) -> Option<&Rc<dyn GraphSource>> {
    graph.code.as_ref()
}

#[must_use]
pub fn get_exceptions(graph: &GraphContext) -> &Vec<GraphException> {
    &graph.exceptions
}

#[must_use]
pub fn base_get_sub_graphs(_graph: &GraphContext) -> Vec<(String, GraphContext)> {
    Vec::new()
}

pub fn init(graph: &mut GraphContext, _local_data: &dyn BaseLocalData) {
    if graph.heads.is_some() {
        return;
    }
    let heads = match &graph.code {
        Some(code) => {
            let code = code.clone();
            let exceptions = graph.exceptions.clone();
            make_graph(graph, &code, &mut Vec::new(), &exceptions)
        }
        None => Vec::new(),
    };
    graph.heads = Some(heads);
    invalidate_reachability_cache(graph);
}

pub fn base_check_part(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _prev: Option<&GraphPartRef>,
    part: &GraphPartRef,
) -> Option<GraphPartRef> {
    Some(part.clone())
}

#[must_use]
pub fn base_check_ip(_graph: &GraphContext, ip: i32) -> i32 {
    ip
}

pub fn base_check_graph(_graph: &GraphContext, _all_blocks: &[GraphPartRef]) {}

#[must_use]
pub fn base_get_next_parts(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
) -> Vec<GraphPartRef> {
    part.borrow().next_parts.clone()
}

pub fn base_prepare_branch_local_data(
    graph: &GraphContext,
    local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
) -> Rc<std::cell::RefCell<dyn BaseLocalData>> {
    let _ = graph;
    local_data.clone()
}

#[must_use]
pub fn base_backup_walked_local_data(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
) -> Option<Box<dyn std::any::Any>> {
    None
}

pub fn base_restore_walked_local_data(
    _graph: &GraphContext,
    _local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    _backup: Option<Box<dyn std::any::Any>>,
) {
}

#[must_use]
pub fn get_part_items(graph: &GraphContext, part: &GraphPartRef) -> Vec<SourceId> {
    let mut ret: Vec<SourceId> = Vec::new();
    let Some(code) = &graph.code else {
        return ret;
    };
    let mut current = part.clone();
    loop {
        let (height, next) = {
            let borrowed = current.borrow();
            let next = if borrowed.next_parts.len() == 1
                && borrowed.next_parts[0].borrow().refs.len() == 1
            {
                Some(borrowed.next_parts[0].clone())
            } else {
                None
            };
            (borrowed.get_height(), next)
        };
        for i in 0..height {
            let pos = current.borrow().get_pos_at(i);
            if pos < code.size() && pos >= 0 {
                let item = code.get(pos);
                if !item.is_jump() {
                    ret.push(item);
                }
            }
        }
        match next {
            Some(next_part) => current = next_part,
            None => break,
        }
    }
    ret
}

pub fn base_make_all_commands(
    _graph: &GraphContext,
    commands: &mut Vec<ItemId>,
    stack: &mut TranslateStack,
) {
    stack.finish_block_make_branch(commands, true);
}

pub fn base_make_all_commands_stmt(
    _graph: &GraphContext,
    cx: &print_state::PrintCx<'_>,
    commands: &mut Vec<crate::ir::Stmt>,
    stack: &mut TranslateStack,
) {
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    stack.finish_block_stmts(commands, true, &ld.shared, &ld.state, dialect);
}
