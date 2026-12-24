//! Unit tests for the `abc-emit` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod emitter_act_defaults;
mod emitter_activation;
mod emitter_basics;
mod emitter_census_facts;
mod emitter_cinit_class_ref;
mod emitter_cinit_construct;
mod emitter_class_facts;
mod emitter_computed_call;
mod emitter_constructprop;
mod emitter_debug;
mod emitter_debug_path;
mod emitter_debug_repro;
mod emitter_dxns;
mod emitter_error_display;
mod emitter_features;
mod emitter_field_init_closures;
mod emitter_fixtures;
mod emitter_forms;
mod emitter_implements_ordinal;
mod emitter_import_facts;
mod emitter_incr;
mod emitter_init_order;
mod emitter_intsuffix;
mod emitter_library_dynamic;
mod emitter_library_members;
mod emitter_literal_ns;
mod emitter_logical;
mod emitter_metadata;
mod emitter_metadata_goto_file;
mod emitter_namespace_facts;
mod emitter_nostrict;
mod emitter_outside_pkg;
mod emitter_own_class_placeholder;
mod emitter_receiver_bytes;
mod emitter_receiver_facts;
mod emitter_receivers;
mod emitter_return_conditional;
mod emitter_scope_depth;
mod emitter_scope_order;
mod emitter_scope_set;
mod emitter_script_metadata_order;
mod emitter_shape_ops;
mod emitter_shapes;
mod emitter_sticky_arguments;
mod emitter_super_pkg;
mod emitter_switch;
mod emitter_trailing;
mod emitter_typed;
mod emitter_vector;
mod emitter_wildcard_fn;
mod instr_ir;
mod instr_ir_corpus;
mod merge_peephole;
mod merge_support;
mod operands;
mod optimizer_ir_file;
mod optimizer_parallel;
mod optimizer_pool;
mod optimizer_pool_ordering;
mod optimizer_pool_resolved;
mod optimizer_ruffle;
mod optimizer_stage4;
mod optimizer_treesshake;
mod optimizer_treesshake_roots;
mod probe_decimal;
mod probe_numbers;
mod ruffle_harness;
mod structured;
mod verify;
