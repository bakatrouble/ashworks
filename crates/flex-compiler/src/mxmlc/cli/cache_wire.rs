//! Persistent-cache wiring for one compile (slice 1): the opt-in
//! directory flag plus the adapter-options fingerprint hashed into
//! every cache key. See `docs/workflow/incremental.md` for the key
//! contract and the exclusions (check mode, kept generated sources).

use std::path::PathBuf;

use flex_compiler_core::{NamespaceManifests, SourcePath};

use super::compile::CompileRequest;

/// Cache directory for this compile, or `None` when disabled.
/// Check mode never reads or writes the cache (its contract is
/// diagnostics-only; see `docs/workflow/check-mode.md`).
pub(crate) fn cache_settings(
    request: &CompileRequest<'_>,
    strict: bool,
    defines: &[(String, String)],
    keep_generated: bool,
    locales: &[String],
    source_path: &SourcePath,
    manifests: &NamespaceManifests,
) -> (Option<PathBuf>, String) {
    let dir = if request.args.is_check_mode() || keep_generated {
        // Kept generated sources are a `generate` side effect
        // (adapters write them during the call); a cache hit would
        // skip the writes, so caching is disabled while the flag is
        // in effect.
        None
    } else {
        request
            .args
            .compiler
            .incremental_cache_dir
            .as_deref()
            .map(PathBuf::from)
    };
    // Catalog-cache dir resolution (flex-swc): an explicit
    // `--incremental-cache-dir` also hosts the shared SWC catalog
    // cache under its `catalogs/` subdirectory (env overrides
    // still win; see `resolve_catalog_cache_dir`).
    if let Some(dir) = &dir {
        flex_swc::note_catalog_cache_dir(dir);
    }
    let config = &request.config;
    let keep_embed = config
        .compiler
        .keep_as3_metadata
        .value
        .iter()
        .any(|name| name == "Embed");
    let options = format!(
        "strict={strict};debug={};optimize={};keep_embed={keep_embed};\
         binding_warnings={};warnings={};defines={defines:?};\
         compat={:?};resource_hack={};locales={locales:?};\
         source_path={:?};flexlib={};target={};omit_trace={};manifests={}",
        config.compiler.debug.value,
        config.compiler.optimize.value,
        config.compiler.show_binding_warnings.value,
        config.compiler.warnings.value,
        request.args.compiler.compiler_mxml_compatibility_version,
        request
            .args
            .compiler
            .compiler_resource_hack
            .unwrap_or(false),
        source_path.directories,
        request.tokens.flexlib,
        request.target,
        config.compiler.omit_trace_statements.value,
        manifests.fingerprint(),
    );
    (dir, options)
}
