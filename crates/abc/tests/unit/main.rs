//! Unit tests for the `abc` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod abc;
mod constant_pool;
mod emitter_act_defaults;
mod emitter_activation;
mod emitter_basics;
mod emitter_cinit_class_ref;
mod emitter_cinit_construct;
mod emitter_computed_call;
mod emitter_constructprop;
mod emitter_debug;
mod emitter_debug_path;
mod emitter_debug_repro;
mod emitter_dxns;
mod emitter_features;
mod emitter_field_init_closures;
mod emitter_forms;
mod emitter_helpers;
mod emitter_implements_ordinal;
mod emitter_incr;
mod emitter_init_order;
mod emitter_intsuffix;
mod emitter_library_dynamic;
mod emitter_library_members;
mod emitter_literal_ns;
mod emitter_logical;
mod emitter_metadata;
mod emitter_metadata_goto_file;
mod emitter_nostrict;
mod emitter_receivers;
mod emitter_return_conditional;
mod emitter_scope_depth;
mod emitter_scope_order;
mod emitter_scope_set;
mod emitter_script_metadata_order;
mod emitter_shape_ops;
mod emitter_shapes;
mod emitter_sticky_arguments;
mod emitter_switch;
mod emitter_trailing;
mod emitter_typed;
mod emitter_vector;
mod emitter_wildcard_fn;
mod merge_basic;
mod merge_parallel;
mod merge_peephole;
mod merge_real;
mod merge_support;
mod operands;
mod optimizer;
mod optimizer_const_branch;
mod optimizer_const_fold;
mod optimizer_const_harness;
mod optimizer_fuzz;
mod optimizer_ir;
mod optimizer_ir_file;
mod optimizer_parallel;
mod optimizer_passes;
mod optimizer_pool;
mod optimizer_pool_more;
mod optimizer_pool_resolved;
mod optimizer_pure_pop;
mod optimizer_ruffle;
mod optimizer_stage4;
mod optimizer_treesshake;
mod optimizer_treesshake_roots;
mod probe_decimal;
mod probe_numbers;
mod reader;
mod ruffle_harness;
mod structured;
mod stub;
mod verify;
mod verify_domains;
