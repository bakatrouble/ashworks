//! Group-form translation of a resolved project target:
//! the typed counterpart of [`super::argv::options_argv`]
//! (kept for the empty-path legacy fallback). Scalar CLI overrides are
//! not dropped here — the layer merge in
//! [`crate::flex::groups_merge`] replaces them, which is the
//! typed equivalent of the argv scalar-drop set.

use std::path::{Path, PathBuf};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

use super::resolve::ResolvedTarget;

/// Application groups for one resolved target (no file-spec —
/// the caller sets it).
pub(crate) fn options_groups(target: &ResolvedTarget) -> MxmlcArgs {
    let opts = &target.compiler;
    let mut args = MxmlcArgs::default();
    args.invocation.load_config.clone_from(&opts.load_config);
    args.tokens.flexlib.clone_from(&target.flexlib);
    args.tokens.configname.clone_from(&target.configname);
    args.output.output.clone_from(&target.output);
    args.target_player
        .target_player
        .clone_from(&opts.target_player);
    args.output_extras.swf_version = opts.swf_version.map(|v| v.to_string());
    args.output_extras.link_report = opts.link_report.as_ref().map(PathBuf::from);
    args.diagnostics
        .diagnostics_format
        .clone_from(&opts.diagnostics_format);
    args.diagnostics_extras.diagnostics_output =
        opts.diagnostics_output.as_ref().map(PathBuf::from);
    args.paths.source_path.clone_from(&opts.source_path);
    args.paths
        .compiler_library_path
        .clone_from(&opts.library_path);
    args.paths
        .compiler_external_library_path
        .clone_from(&opts.external_library_path);
    args.paths.locale.clone_from(&opts.locale);
    args.paths.theme.clone_from(&opts.theme);
    args.paths.namespace.clone_from(&opts.namespace);
    args.compiler.debug = opts.debug;
    args.compiler.optimize = opts.optimize;
    args.compiler.strict = opts.strict;
    args.compiler.accessible = opts.accessible;
    args.compiler.warnings = opts.warnings;
    args.compiler.show_actionscript_warnings = opts.show_actionscript_warnings;
    args.compiler.show_binding_warnings = opts.show_binding_warnings;
    args.compiler.show_deprecation_warnings = opts.show_deprecation_warnings;
    args.compiler.keep_generated_actionscript = opts.keep_generated_actionscript;
    args.compiler.define.clone_from(&opts.defines);
    args.compiler
        .compiler_keep_as3_metadata
        .clone_from(&opts.keep_as3_metadata);
    args.compiler.jobs.clone_from(&opts.jobs);
    args.defaults.use_network = opts.use_network;
    args.defaults.default_size = pair_strings(opts.default_size.as_deref());
    args.defaults.default_background_color = opts.default_background_color.map(|v| v.to_string());
    args.defaults.default_frame_rate = opts.default_frame_rate.map(|v| v.to_string());
    args.defaults.default_script_limits = pair_strings(opts.default_script_limits.as_deref());
    args.swc_rsl
        .compiler_include_libraries
        .clone_from(&opts.include_libraries);
    args.swc_rsl
        .include_resource_bundles
        .clone_from(&opts.include_resource_bundles);
    args.swc_rsl
        .runtime_shared_library_path
        .clone_from(&opts.runtime_shared_library_path);
    args.swc_rsl
        .runtime_shared_libraries
        .clone_from(&opts.runtime_shared_libraries);
    args.swc_rsl.rsl_domain.clone_from(&opts.rsl_domain);
    args.swc_rsl.externs.clone_from(&opts.externs);
    args.swc_rsl.includes.clone_from(&opts.includes);
    args.swc_rsl.static_link_rsl = opts.static_link_runtime_shared_libraries;
    args.swc_rsl.include_inheritance_dependencies_only = opts.include_inheritance_dependencies_only;
    args.swc_rsl.benchmark = opts.benchmark;
    args.swc_rsl
        .resource_bundle_list
        .clone_from(&opts.resource_bundle_list);
    args.swc_rsl.frames_frame = opts
        .frames
        .iter()
        .map(|frame| {
            let mut value = frame.label.clone();
            for class in &frame.classes {
                value.push(',');
                value.push_str(class);
            }
            value
        })
        .collect();
    args
}

/// Pair options project as `[i64; 2]`; the argv form emitted
/// nothing for other lengths, so the typed form keeps that rule.
fn pair_strings(values: Option<&[i64]>) -> Option<Vec<String>> {
    match values {
        Some([a, b]) => Some(vec![a.to_string(), b.to_string()]),
        _ => None,
    }
}

/// Project-side library groups (the compc subset of the target
/// options, derived output, and the `-include-classes` root —
/// the typed counterpart of the pipeline project's
/// `compc_argv_for_target`).
pub(crate) fn library_base_groups(target: &ResolvedTarget) -> CompcInvocation {
    let opts = &target.compiler;
    let output = target.output.clone().unwrap_or_else(|| {
        Path::new(&target.main)
            .with_extension("swc")
            .to_string_lossy()
            .into_owned()
    });
    let (class, added_source) = library_root(target);
    let mut source_path = expanded(&opts.source_path);
    if let Some(source) = &added_source {
        source_path.extend(expanded(std::slice::from_ref(source)));
    }
    CompcInvocation {
        output: Some(output),
        flexlib: target.flexlib.clone(),
        load_config: opts.load_config.clone(),
        target_player: opts.target_player.clone(),
        debug: opts.debug,
        benchmark: opts.benchmark.map(|b| b.to_string()),
        jobs: opts.jobs.clone(),
        source_path,
        library_path: expanded(&opts.library_path),
        external_library_path: expanded(&opts.external_library_path),
        locale: expanded(&opts.locale),
        locale_scan: ash_config::locale_occurrences_from_raw(&opts.locale),
        namespaces: opts.namespace.clone(),
        include_libraries: expanded(&opts.include_libraries),
        include_classes: vec![class],
        keep_as3_metadata: expanded(&opts.keep_as3_metadata),
        ..CompcInvocation::default()
    }
}

/// The compc root for a library target (mirrors the pipeline
/// project's `library_root`): when a source-path root contains
/// `main`, the class is the path relative to the longest such
/// root; otherwise the parent dir is added as a source-path root
/// and the class is the file stem.
fn library_root(target: &ResolvedTarget) -> (String, Option<String>) {
    let main = Path::new(&target.main);
    let best = target
        .compiler
        .source_path
        .iter()
        .filter(|root| !root.is_empty() && !root.contains('{') && main.starts_with(root))
        .max_by_key(|root| Path::new(root).components().count());
    if let Some(root) = best
        && let Ok(rel) = main.strip_prefix(root)
    {
        let parts: Vec<String> = rel
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .filter(|part| !part.is_empty())
            .collect();
        if !parts.is_empty() {
            return (parts.join("."), None);
        }
    }
    let class = main
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let source = main
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.to_string_lossy().into_owned());
    (class, source)
}

/// The compc subset of a CLI segment's application groups (the
/// typed counterpart of the pipeline project's compc flag
/// filter: mxmlc-only flags drop instead of reaching compc).
pub(crate) fn segment_lib_groups(segment: &MxmlcArgs) -> CompcInvocation {
    let shown = |p: &PathBuf| p.to_string_lossy().into_owned();
    CompcInvocation {
        flexlib: segment.tokens.flexlib.clone(),
        configname: segment.tokens.configname.clone(),
        load_config: segment.invocation.load_config.clone(),
        output: segment.output.output.clone(),
        target_player: segment.target_player.target_player.clone(),
        debug: segment.compiler.debug,
        omit_trace_statements: segment.compiler.omit_trace_statements,
        allow_source_path_overlap: segment.compiler.allow_source_path_overlap,
        jobs: segment.compiler.jobs.clone(),
        incremental_cache_dir: segment.compiler.incremental_cache_dir.clone(),
        benchmark: segment.swc_rsl.benchmark.map(|b| b.to_string()),
        link_report: segment.output_extras.link_report.as_ref().map(shown),
        diagnostics_format: segment.diagnostics.diagnostics_format.clone(),
        diagnostics_output: segment
            .diagnostics_extras
            .diagnostics_output
            .as_ref()
            .map(shown),
        check: segment.diagnostics_extras.check,
        source_path: expanded(&segment.paths.source_path),
        library_path: expanded(&segment.paths.compiler_library_path),
        external_library_path: expanded(&segment.paths.compiler_external_library_path),
        locale: expanded(&segment.paths.locale),
        locale_scan: ash_config::locale_occurrences_from_raw(&segment.paths.locale),
        namespaces: segment.paths.namespace.clone(),
        keep_as3_metadata: expanded(&segment.compiler.compiler_keep_as3_metadata),
        ..CompcInvocation::default()
    }
}

/// Comma-expand like compc's argv conversion (split, trim, drop
/// blanks), preserving entry order.
fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}
