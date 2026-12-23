// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph` (the Graph structurer):
//! `Graph.java` and friends, plus the `model/` target items and the
//! `precontinues/` detectors. See
//! for the Java-file -> module map, dependency order and per-file
//! status (PARTIAL entries name the exact deferred methods).

pub mod abstract_graph_target_recursive_visitor;
pub mod abstract_graph_target_visitor;
pub mod basic_prev_next_walker;
pub mod block;
pub mod compilation_exception;
pub mod dotted_chain;
pub mod equals_type_item;
pub mod fast_hasher;
#[expect(
    clippy::module_inception,
    reason = "nested module name mirrors the file-map path"
)]
pub mod graph;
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
pub mod ignore_edges_prev_next_walker;
pub mod item_arena;
pub mod item_enum;
pub mod item_tokens;
pub mod loop_;
pub mod loop_detector;
pub mod mark_item;
pub mod model;
pub mod not_compile_time_item;
pub mod not_equals_type_item;
pub mod precontinues;
pub mod prev_next_walker;
pub mod scope_stack;
pub mod second_pass_data;
pub mod second_pass_exception;
pub mod simple_value;
pub mod source_generator;
pub mod stop_part_kind;
pub mod throw_prev_next_walker;
pub mod throw_state;
pub mod token_render;
pub mod translate_exception;
pub mod translate_stack;
pub mod type_function_item;
pub mod type_item;
pub mod unit_arena;
