//! Unit tests for `flex-compiler-core` (public API only).
//!
//! One module per topic; each file stays under 400 lines.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod abc_copy;
mod abc_emit_bindable;
mod abc_emit_candidates;
mod abc_emit_chains;
mod abc_emit_go_to_file;
mod abc_emit_metadata;
mod abc_vector;
mod adapters;
mod adapters_include;
mod adapters_rewrites;
mod builder_checks;
mod builder_syntax_analyzer;
mod builder_textparser;
mod cache_store;
mod catalog_defs;
mod component_info;
mod css_adapter;
mod driver;
mod driver74_residue;
mod driver_api;
mod driver_bundles;
mod driver_iface;
mod embed_source_twips;
mod error_kind;
mod flex_init_debug;
mod flexinit_order;
mod flexinit_order_big;
mod fxg;
mod gen_imports;
mod gen_includes;
mod gen_kinds;
mod generated;
mod generated_loader;
mod generated_loaders;
mod generated_watchers;
mod grammar_residue;
mod i18n;
mod i18n_escaping;
mod implements;
mod inline_bindings;
mod jobs_adapters;
mod jobs_analyze;
mod jobs_batch2;
mod jobs_batch2_parse1;
mod jobs_batch2_twophase;
mod jobs_batch2_twophase_a;
mod jobs_batch2_waves;
mod jobs_bulk_load;
mod jobs_config;
mod jobs_counting;
mod jobs_generate;
mod jobs_generate_split;
mod jobs_parse;
mod jobs_preprocess;
mod jobs_swc;
mod managed_abc;
mod metadata_deps;
mod model_source;
mod multierr_recovery;
mod mxml_diag_followup;
mod mxml_package_deps;
mod mxml_script_diag;
mod object_literal_checks;
mod package_function_deps;
mod placeholders;
mod prelink;
mod prelink_codegen;
mod prelink_generated;
mod private_subtree;
mod probe_as3type;
mod probe_bigres;
mod probe_i18n;
mod probe_logger;
mod probe_longtail;
mod probe_manifest;
mod probe_miscres;
mod probe_resid;
mod probe_utilconf;
mod probe_webtier;
mod recovery;
mod renderer_origin;
mod renderer_units;
mod repeater_parent;
mod resolve;
mod resolve_phases;
mod resolve_phases_chain;
mod resolve_phases_harness;
mod resolve_pull;
mod resolve_sibling;
mod sibling_resolution;
mod skin_embed;
mod source_identity;
mod sourcepath;
mod sourcepath_resolve;
mod sourcepath_sibling;
mod state_override_views;
mod structdiag;
mod styles_block_order;
mod styles_replay;
mod tickets;
mod tickets_graph;
mod timeline;
mod watcher_dep;
mod watcher_identity;
mod xfl_adapter;

mod binding_chains;
mod binding_twoway_syntax;
