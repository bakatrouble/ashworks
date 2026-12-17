// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model`: the target items
//! (one Rust module per Java `*Item.java`) and `LocalData`.
//! Item modules land slice by slice in dependency order; see
//! `docs/workflow/ffdec-lib-port.md`.

pub mod any_item;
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
