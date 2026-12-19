//! Unit tests for the compc CLI (CLI/config/root phases).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod args;
mod benchmark_output;
mod bundle_props;
mod catalog_jobs;
mod catalog_mod;
mod catalog_roots;
mod config_alias;
mod config_omit_trace;
mod config_parse;
mod debug_default;
mod deps;
mod deps_roots;
mod digest;
mod factory;
mod incremental_cache;
mod jobs;
mod jobs_multiroots;
mod namespace_roots;
mod option_def_meta;
mod order;
mod output;
mod overlap;
mod repro_build;
mod roots;
mod structdiag;
mod watch_compose;
mod watch_harness;
mod watch_mode;
