//! `mxmlc` unit tests (public API only).
//!
//! CLI behavior is driven through the public entry point
//! [`ash_compiler::mxmlc::cli::run`]; `movie`/`staging` helpers are exercised through
//! their public functions. No test reaches private helpers.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod benchmark_output;
mod bundle_info_link;
mod cfgap_script_defines;
mod check_mode;
mod cli_basic;
mod cli_diagnostics;
mod cli_flags;
mod cli_probe_config;
mod cli_reference;
mod collect_parallel;
mod compat_wire;
mod component_warn;
mod config_alias;
mod config_env_merge;
mod config_meta;
mod config_omit_trace;
mod config_parse;
mod config_toml;
mod drive_post;
mod incremental_cache;
mod incremental_cache2;
mod jobs_equivalence;
mod keep_generated;
mod licenses_inert;
mod link_external_config;
mod link_report_names;
mod link_swc;
mod movie_asset_order;
mod movie_assets;
mod movie_broken_image;
mod movie_cursors;
mod movie_link;
mod movie_merge_order;
mod movie_meta;
mod movie_metadata;
mod movie_optroots;
mod movie_seeds;
mod movie_splash;
mod movie_timeline;
mod multi_parallel;
mod multi_target;
mod multierr_cli;
mod optimizer_cli;
mod optimizer_cli_roots;
mod optimizer_cli_ruffle;
mod optimizer_jobs;
mod probe_webtier;
mod project_check;
mod project_convert;
mod project_convert_run;
mod project_toml;
mod project_toml_run;
mod project_toml_slice2;
mod report_externs;
mod ruffle_harness;
mod ruffle_semantic;
mod sourcepath_overlap;
mod staging_config;
mod staging_locale_rules;
mod staging_paths;
mod staging_pull;
mod staging_source_properties;
mod structdiag_cli;
mod watch_compose;
mod watch_harness;
mod watch_mode;
mod watch_project;
mod watch_refresh;
mod xfl_all_scripts;
mod xfl_target;
