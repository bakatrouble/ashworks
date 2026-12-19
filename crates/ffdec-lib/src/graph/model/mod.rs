// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model`: the target items
//! (one Rust module per Java `*Item.java`) and `LocalData`.
//! Item modules land slice by slice in dependency order; see
//! `docs/workflow/ffdec-lib-port.md`.

pub mod and_item;
pub mod and_or_items;
pub mod any_item;
pub mod block_item;
pub mod break_item;
pub mod comma_expression_item;
pub mod continue_item;
pub mod dowhile_item;
pub mod duplicate_item;
pub mod duplicate_source_item;
pub mod for_item;
pub mod goto_item;
pub mod if_item;
pub mod ir_only_item;
pub mod loop_item;
pub mod not_item;
pub mod or_item;
pub mod parenthesis_item;
pub mod pop_item;
pub mod push_item;
pub mod script_end_item;
pub mod set_temporary_item;
pub mod swap_item;
pub mod switch_item;
pub mod temporary_item;
pub mod ternar_op_item;
pub mod universal_loop_item;
pub mod while_item;

pub mod binary_op;
pub mod binary_op_item;
pub mod branch_stack_resistant;
pub mod callable;
pub mod comment_item;
pub mod compoundable_binary_op;
pub mod default_item;
pub mod doc_comment_item;
pub mod empty_command;
pub mod exit_item;
pub mod false_item;
pub mod has_temp_index;
pub mod integer_value_item;
pub mod integer_value_type_item;
pub mod label_item;
pub mod local_data;
pub mod logical_op_item;
pub mod true_item;
pub mod unary_op;
pub mod unary_op_item;
pub mod unbounded_type_item;
