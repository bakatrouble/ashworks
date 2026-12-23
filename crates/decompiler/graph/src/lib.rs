// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-graph`: the graph engine of the FFDec port
//! (Java `com.jpexs.decompiler.graph`): translation
//! driver (`GraphContext` below), item arena/model,
//! IR lowering/printing under `ir`, and the dialect
//! seams the AVM1/AVM2 crates implement. Depends on
//! `ffdec-swf` only (plus shared ash crates).

pub mod abc_indexing;
pub mod abc_namespaces;
pub mod abstract_graph_target_recursive_visitor;
pub mod abstract_graph_target_visitor;
pub mod action;
pub mod action_base;
pub mod action_execute;
pub mod action_graph_source;
pub mod action_list;
pub mod action_list_fix;
pub mod action_list_mutate;
pub mod action_local_data;
pub mod action_model;
pub mod action_parse_exception;
pub mod action_script_array;
pub mod action_script_function;
pub mod action_script_object;
pub mod action_script_with;
pub mod action_second_pass;
pub mod action_special;
pub mod action_wire;
pub mod as2_method;
pub mod as2_trait;
pub mod as2_variable;
pub mod asm_parsed_symbol;
pub mod assigned_value;
pub mod avm2_code;
pub mod avm2_constant_pool;
pub mod avm2_instructions;
pub mod avm2_model;
pub mod base_local_data;
pub mod basic_prev_next_walker;
pub mod block;
pub mod compilation_exception;
pub mod configuration;
pub mod container_ops;
pub mod convert_data;
pub mod convert_exception;
pub mod decimal128;
pub mod decimal128_dpd_table;
pub mod decl_tokens;
pub mod deobfuscation_level;
pub mod deobfuscation_listener;
pub mod depth_state_object_adapter;
pub mod display_object;
pub mod ecma;
pub mod equals_type_item;
pub mod eval_value;
/// Fast hasher (defined in `ffdec-swf::fast_hasher`, the
/// leaf container crate); re-exported here for the
/// existing `graph::fast_hasher` path.
pub use ffdec_swf::fast_hasher;
pub mod final_process_local_data;
pub mod finalize;
pub mod flasm_lexer;
pub mod float4;
pub mod graph_exception;
pub mod graph_part;
pub mod graph_part_change_exception;
pub mod graph_part_edge;
pub mod graph_part_marked_array_list;
pub mod graph_part_queue;
pub mod graph_path;
pub mod graph_source;
pub mod graph_source_item;
pub mod graph_source_item_container;
pub mod graph_source_item_pos;
pub mod graph_target_dialect;
pub mod graph_target_item;
pub mod graph_target_recursive_visitor_interface;
pub mod graph_target_visitor_interface;
pub mod hilight;
pub mod hooks;
pub mod identifiers_print;
pub mod ifs;
pub mod ignore_edges_prev_next_walker;
pub mod ir;
pub mod item_arena;
pub mod item_enum;
pub mod item_tokens;
pub mod local_data_area;
pub mod loop_;
pub mod loop_detector;
pub mod loops;
pub mod mark_item;
pub mod method_cache;
pub mod method_render;
pub mod model;
pub mod namespace_item;
pub mod namespaces;
pub mod not_compile_time_item;
pub mod not_equals_type_item;
pub mod precontinues;
pub mod prev_next_walker;
pub mod print;
pub mod reachability;
pub mod scope_stack;
pub mod script_model;
pub mod script_value;
pub mod second_pass_data;
pub mod second_pass_exception;
pub mod simple_value;
pub mod source_generator;
pub mod source_generator_local_data;
pub mod stage;
pub mod stop_part_kind;
pub mod structure;
pub mod swf_decompiler_plugin;
pub mod switches;
pub mod throw_prev_next_walker;
pub mod throw_state;
pub mod token_render;
pub mod trait_convert_hooks;
pub mod translate_exception;
pub mod translate_stack;
pub mod type_function_item;
pub mod type_item;
pub mod unit_arena;
pub mod value_kind;

use std::rc::Rc;

use self::reachability::reachability_plumbing::invalidate_reachability_cache;
use self::structure::make_graph::make_graph;
use crate::base_local_data::BaseLocalData;
use crate::final_process_local_data::FinalProcessLocalData;
use crate::graph_exception::GraphException;
use crate::graph_part::GraphPartRef;
use crate::graph_source::GraphSource;
use crate::graph_target_dialect::GraphTargetDialect;
use crate::item_arena::ItemId;
use crate::item_arena::SourceId;
use crate::translate_stack::TranslateStack;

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
    pub hooks: Option<Rc<dyn hooks::hooks_trait::GraphHooks>>,

    /// Reachability/closure caches (see
    /// `reachability_state`).
    pub reach: reachability::reachability_state::ReachabilityState,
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
        reach: reachability::reachability_state::ReachabilityState::new(),
    }
}

#[must_use]
pub fn new_graph_context_with_hooks(
    dialect: Option<Rc<dyn GraphTargetDialect>>,
    code: Option<Rc<dyn GraphSource>>,
    exceptions: Vec<GraphException>,
    start_ip: i32,
    hooks: Rc<dyn hooks::hooks_trait::GraphHooks>,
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
    cx: &print::print_state::PrintCx<'_>,
    commands: &mut Vec<ir::Stmt>,
    stack: &mut TranslateStack,
) {
    let ld = cx.inputs.ir_ld();
    let dialect = cx.inputs.dialect();
    stack.finish_block_stmts(commands, true, &ld.shared, &ld.state, dialect);
}
