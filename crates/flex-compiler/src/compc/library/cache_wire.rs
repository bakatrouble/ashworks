//! Persistent-cache wiring for the payload compile (slice 2):
//! the opt-in `--incremental-cache-dir` plus the adapter-options
//! fingerprint hashed into every cache key. Same spelling and
//! semantics as `mxmlc-cli` (see `docs/workflow/incremental.md`),
//! including the check-mode exclusion: check mode never reads or
//! writes the cache (diagnostics-only contract).

use flex_compiler_core::CompileConfig;

use crate::compc::args::CompcArgs;
use crate::compc::config::Config;

/// Driver config for `compile_payloads`: the previous
/// `CompileConfig::default()` pipeline plus the jobs knob (FLEX-1)
/// and the two cache fields. With the cache flag absent the cache
/// hook stays inert and the pipeline is byte-identical to before.
pub(super) fn driver_config(args: &CompcArgs, config: &Config) -> CompileConfig {
    let incremental_options = format!(
        "debug={};optimize={};strict={};omit_trace={};flexlib={};target_player={};\
         source_path={:?};keep_as3_metadata={:?};locales={:?};library_path={:?}",
        config.debug,
        config.optimize,
        config.strict,
        config.omit_trace_statements,
        config.flexlib,
        config.target_player,
        args.source_path,
        config.keep_as3_metadata,
        config.locales,
        config.library_path,
    );
    let incremental_cache_dir = if args.is_check_mode() {
        None
    } else {
        args.incremental_cache_dir
            .as_deref()
            .map(std::path::PathBuf::from)
    };
    // Catalog-cache dir resolution (flex-swc): an explicit
    // `--incremental-cache-dir` also hosts the shared SWC catalog
    // cache under its `catalogs/` subdirectory (env overrides
    // still win; see `resolve_catalog_cache_dir`).
    if let Some(dir) = &incremental_cache_dir {
        flex_swc::note_catalog_cache_dir(dir);
    }
    CompileConfig {
        jobs: args.effective_jobs(),
        benchmark_details: flex_compiler_core::benchmark_details_level(
            config.benchmark_compiler_details,
        ),
        incremental_cache_dir,
        incremental_options,
        incremental_source_path: args
            .source_path
            .iter()
            .map(std::path::PathBuf::from)
            .collect(),
        ..CompileConfig::default()
    }
}
