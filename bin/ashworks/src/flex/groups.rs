//! Direct typed-config front end: the parsed `ashworks`
//! surface becomes pipeline config groups (`MxmlcArgs` /
//! `CompcArgs`) for [`ash_compiler::compile_typed`], with no argv
//! generation on the run path. The argv translator in
//! [`super::translate`] remains as the compatibility render
//! behind the public `translate()` (exact-argv tests pin it);
//! [`super::run`] never calls it for ordinary compiles.
//!
//! Comma-list expansion mirrors compc's argv conversion
//! (`push_list` pieces: split, trim, drop blanks); locale
//! occurrences are carried explicitly for compc (one plain
//! occurrence per raw `--locale` entry, the argv-scan shape).

use std::path::PathBuf;

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

use super::args::{Command, CommonArgs, LibraryArgs};

/// Pipeline groups for one full `build`/`check`/`dump-config`
/// invocation (output/dump/check slots, `--target` specs and
/// positional targets included). Other subcommands have no
/// application groups (library converts separately; the rest
/// never reach the compile pipeline).
pub(crate) fn command_groups(command: &Command) -> MxmlcArgs {
    match command {
        Command::Build(args) => {
            let mut groups = common_groups(&args.common);
            groups.output.output.clone_from(&args.output.output);
            groups.file_specs.clone_from(&args.targets);
            groups
        }
        Command::Check(args) => {
            let mut groups = common_groups(&args.common);
            groups.diagnostics_extras.check = Some(true);
            groups.file_specs.clone_from(&args.targets);
            groups
        }
        Command::DumpConfig(args) => {
            let mut groups = common_groups(&args.common);
            groups.output_extras.dump_config = Some(PathBuf::from(&args.output));
            groups.file_specs.clone_from(&args.targets);
            groups
        }
        Command::Library(_)
        | Command::ConvertConfig(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Digest(_)
        | Command::Font(_)
        | Command::Deps(_)
        | Command::Locale(_)
        | Command::Asc(_)
        | Command::Doc(_)
        | Command::Debug(_)
        | Command::Inspect(_)
        | Command::Verify(_)
        | Command::Completions(_) => MxmlcArgs::default(),
    }
}

/// The CLI segment groups project mode layers over project-file
/// options: every shared flag except `--project`, `--target`
/// specs and positional targets (the segment `segment_argv`
/// renders, as groups).
pub(crate) fn segment_groups(command: &Command) -> MxmlcArgs {
    let mut groups = match command {
        Command::Build(args) => {
            let mut groups = common_groups(&args.common);
            groups.output.output.clone_from(&args.output.output);
            groups
        }
        Command::Check(args) => {
            let mut groups = common_groups(&args.common);
            groups.diagnostics_extras.check = Some(true);
            groups
        }
        Command::DumpConfig(args) => {
            let mut groups = common_groups(&args.common);
            groups.output_extras.dump_config = Some(PathBuf::from(&args.output));
            groups
        }
        Command::Library(_)
        | Command::ConvertConfig(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Digest(_)
        | Command::Font(_)
        | Command::Deps(_)
        | Command::Locale(_)
        | Command::Asc(_)
        | Command::Doc(_)
        | Command::Debug(_)
        | Command::Inspect(_)
        | Command::Verify(_)
        | Command::Completions(_) => MxmlcArgs::default(),
    };
    groups.invocation.project = None;
    groups.output_extras.target.clear();
    groups.file_specs.clear();
    groups
}

/// Shared `CommonArgs` fields into fresh application groups
/// (everything except the per-subcommand output/dump/check slots
/// and targets, which the callers add).
fn common_groups(common: &CommonArgs) -> MxmlcArgs {
    let mut args = MxmlcArgs::default();
    args.tokens.flexlib.clone_from(&common.tokens.flexlib);
    args.tokens.configname.clone_from(&common.tokens.configname);
    // AIR mode (`amxmlc`): the `air` config unless the user
    // named a configname explicitly (the launcher's injection;
    // an explicit `--configname` wins).
    if common.invocation.air && args.tokens.configname.is_none() {
        args.tokens.configname = Some("air".to_string());
    }
    args.invocation
        .load_config
        .clone_from(&common.invocation.load_config);
    args.invocation
        .project
        .clone_from(&common.invocation.project);
    args.target_player
        .target_player
        .clone_from(&common.target_player.target_player);
    args.output_extras
        .swf_version
        .clone_from(&common.output_scalars.swf_version);
    args.output_extras.link_report = common
        .output_scalars
        .link_report
        .as_ref()
        .map(PathBuf::from);
    args.output_extras
        .target
        .clone_from(&common.remainder.target);
    args.diagnostics
        .diagnostics_format
        .clone_from(&common.diagnostics.diagnostics_format);
    if args.diagnostics.diagnostics_format.is_none() && common.remainder.json {
        args.diagnostics.diagnostics_format = Some("json".to_string());
    }
    args.diagnostics_extras.diagnostics_output = common
        .remainder
        .diagnostics_output
        .as_ref()
        .map(PathBuf::from);
    args.diagnostics_extras
        .max_errors
        .clone_from(&common.remainder.max_errors);
    let paths = &common.paths;
    args.paths.source_path.clone_from(&paths.source_path);
    args.paths
        .compiler_library_path
        .clone_from(&paths.library_path);
    args.paths
        .compiler_external_library_path
        .clone_from(&paths.external_library_path);
    args.paths.locale.clone_from(&paths.locale);
    args.paths.theme.clone_from(&paths.theme);
    args.paths.namespace.clone_from(&paths.namespace);
    let toggles = &common.toggles;
    args.compiler.debug = toggles.debug;
    args.compiler.optimize = toggles.optimize;
    args.compiler.strict = toggles.strict;
    let flags = &common.compiler_flags;
    args.compiler.accessible = flags.accessible;
    args.compiler.as3 = flags.as3;
    args.compiler.es = flags.es;
    args.compiler.warnings = flags.warnings;
    args.compiler.keep_generated_actionscript = flags.keep_generated_actionscript;
    args.compiler.show_actionscript_warnings = flags.show_actionscript_warnings;
    args.compiler.show_binding_warnings = flags.show_binding_warnings;
    args.compiler.show_deprecation_warnings = flags.show_deprecation_warnings;
    args.compiler.omit_trace_statements = flags.omit_trace_statements;
    args.compiler.allow_source_path_overlap = flags.allow_source_path_overlap;
    args.compiler.define.clone_from(&flags.define);
    args.compiler
        .compiler_keep_as3_metadata
        .clone_from(&flags.keep_as3_metadata);
    args.compiler.jobs.clone_from(&flags.jobs);
    args.compiler
        .incremental_cache_dir
        .clone_from(&flags.incremental_cache_dir);
    args.compiler.generate_frame_loader = flags.generate_frame_loader;
    args.dotted.tools_locale.clone_from(&flags.tools_locale);
    args.dotted.projector.clone_from(&flags.projector);
    args.dotted.raw_metadata.clone_from(&flags.raw_metadata);
    common_tail_groups(common, &mut args);
    args
}

/// SWC/RSL lists, remainder and movie defaults of `common_groups`
/// (split for the layout cap).
fn common_tail_groups(common: &CommonArgs, args: &mut MxmlcArgs) {
    let lists = &common.swc_lists;
    args.swc_rsl.externs.clone_from(&lists.externs);
    args.swc_rsl.includes.clone_from(&lists.includes);
    args.swc_rsl
        .compiler_include_libraries
        .clone_from(&lists.include_libraries);
    args.swc_rsl
        .include_resource_bundles
        .clone_from(&lists.include_resource_bundles);
    args.swc_rsl
        .runtime_shared_library_path
        .clone_from(&lists.runtime_shared_library_path);
    args.swc_rsl
        .runtime_shared_libraries
        .clone_from(&lists.runtime_shared_libraries);
    args.swc_rsl.rsl_domain.clone_from(&lists.rsl_domain);
    let remainder = &common.swc_remainder;
    args.swc_rsl.static_link_rsl = remainder.static_link_runtime_shared_libraries;
    args.swc_rsl.include_inheritance_dependencies_only =
        remainder.include_inheritance_dependencies_only;
    args.swc_rsl.benchmark = remainder.benchmark;
    args.swc_rsl
        .resource_bundle_list
        .clone_from(&remainder.resource_bundle_list);
    let defaults = &common.movie_defaults;
    args.defaults.use_network = defaults.use_network;
    args.defaults
        .default_size
        .clone_from(&defaults.default_size);
    args.defaults
        .default_background_color
        .clone_from(&defaults.default_background_color);
    args.defaults
        .default_script_limits
        .clone_from(&defaults.default_script_limits);
    args.defaults
        .default_frame_rate
        .clone_from(&defaults.default_frame_rate);
}

/// `ashworks library` args as pipeline `CompcArgs` (comma lists
/// expanded like compc's argv conversion; `strict` and
/// `verbose-stacktraces` drop here exactly as compc's own
/// conversion drops them — the argv render keeps them only for
/// the `translate()` compatibility surface).
pub(crate) fn library_groups(parsed: &LibraryArgs) -> CompcInvocation {
    // AIR mode (`acompc`): the `air` config unless explicit.
    let configname = parsed
        .tokens
        .configname
        .clone()
        .or_else(|| parsed.invocation.air.then(|| "air".to_string()));
    let diagnostics_format = parsed
        .diagnostics
        .diagnostics_format
        .clone()
        .or_else(|| parsed.json.then(|| "json".to_string()));
    let toggles = &parsed.toggles;
    let paths = &parsed.paths;
    let includes = &parsed.includes;
    let remainder = &parsed.output_remainder;
    CompcInvocation {
        flexlib: parsed.tokens.flexlib.clone(),
        configname,
        load_config: parsed.invocation.load_config.clone(),
        output: parsed.output.output.clone(),
        target_player: parsed.target_player.target_player.clone(),
        compute_digest: toggles.compute_digest,
        debug: toggles.debug,
        omit_trace_statements: toggles.omit_trace_statements,
        allow_source_path_overlap: toggles.allow_source_path_overlap,
        benchmark: toggles.benchmark.map(|b| b.to_string()),
        benchmark_compiler_details: toggles.benchmark_compiler_details.clone(),
        jobs: toggles.jobs.clone(),
        incremental_cache_dir: toggles.incremental_cache_dir.clone(),
        check: toggles.check,
        keep_as3_metadata: expanded(&toggles.keep_as3_metadata),
        source_path: expanded(&paths.source_path),
        library_path: expanded(&paths.library_path),
        external_library_path: expanded(&paths.external_library_path),
        locale: expanded(&paths.locale),
        locale_scan: ash_config::locale_occurrences_from_raw(&paths.locale),
        namespaces: paths.namespace.clone(),
        include_classes: expanded(&includes.include_classes),
        include_sources: expanded(&includes.include_sources),
        include_namespaces: expanded(&includes.include_namespaces),
        include_resource_bundles: expanded(&includes.include_resource_bundles),
        include_files: includes.include_files.clone(),
        include_libraries: expanded(&includes.include_libraries),
        directory: remainder.directory.unwrap_or(false),
        size_report: remainder.size_report.clone(),
        link_report: remainder.link_report.clone(),
        diagnostics_format,
        diagnostics_output: remainder.diagnostics_output.clone(),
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

/// Whether a typed run would bypass the pipeline's empty-path
/// rejections (`Option<PathBuf>` argv fields reject an empty
/// `=` value at parse). Such invocations keep the legacy argv
/// path so the reference-shaped diagnostic is preserved.
pub(crate) fn has_empty_path_field(args: &MxmlcArgs) -> bool {
    let empty = |p: &Option<PathBuf>| p.as_ref().is_some_and(|v| v.as_os_str().is_empty());
    empty(&args.output_extras.link_report)
        || empty(&args.diagnostics_extras.diagnostics_output)
        || empty(&args.output_extras.dump_config)
}

/// The CLI segment of a pipeline subcommand: every flag token
/// except `--project`, `--target` specs and positional targets
/// (the project layer in [`crate::flex::project`] consumes those
/// itself and appends this segment per target). Order matches
/// [`super::translate::command_argv`]'s flag prefix exactly, output/dump slot and
/// `--check` included.
pub(crate) fn segment_argv(command: &Command) -> Vec<String> {
    match command {
        Command::Build(args) => super::translate::segment_for(
            &args.common,
            args.output.output.as_deref(),
            None,
            false,
            false,
        ),
        Command::Check(args) => {
            super::translate::segment_for(&args.common, None, None, true, false)
        }
        Command::DumpConfig(args) => {
            super::translate::segment_for(&args.common, None, Some(&args.output), false, false)
        }
        Command::Completions(_)
        | Command::ConvertConfig(_)
        | Command::Library(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Digest(_)
        | Command::Font(_)
        | Command::Deps(_)
        | Command::Locale(_)
        | Command::Asc(_)
        | Command::Doc(_)
        | Command::Debug(_)
        | Command::Inspect(_)
        | Command::Verify(_) => Vec::new(),
    }
}
