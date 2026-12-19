//! Library-target conversion for the project layer: a resolved
//! flex target becomes the pipeline project's `TargetConfig`
//! (the shared subset only), compiles through the pipeline's
//! own `compc_argv`, with CLI-overridden scalars stripped and
//! the compc-filtered CLI segment appended (mirrors
//! `crates/flex-compiler/src/mxmlc/cli/project/compc.rs`).

use std::collections::HashSet;

use super::resolve::ResolvedTarget;
use super::types::TargetKind;

/// The pipeline-project view of a resolved target: the shared
/// option subset mapped field-for-field. Flex-only options
/// (`include-resource-bundles`, `rsl-domain`,
/// `include-inheritance-dependencies-only`, `benchmark`,
/// `resource-bundle-list`, `link-report`,
/// `diagnostics-*`, `[project] configname`) have no pipeline
/// field and drop out here — for library targets that matches
/// the pipeline's documented compc-subset behaviour (mxmlc-only
/// options are dropped for library compiles only).
fn pipeline_target(target: &ResolvedTarget) -> flex_compiler::mxmlc::cli::project::TargetConfig {
    let opts = &target.compiler;
    flex_compiler::mxmlc::cli::project::TargetConfig {
        name: target.name.clone(),
        kind: match target.kind {
            // XFL targets never reach compc conversion (exec
            // routes them through the application path); the
            // pipeline view maps them to Application.
            TargetKind::Application | TargetKind::Xfl => {
                flex_compiler::mxmlc::cli::project::TargetKind::Application
            }
            TargetKind::Library => flex_compiler::mxmlc::cli::project::TargetKind::Library,
        },
        main: target.main.clone(),
        output: target.output.clone(),
        flexlib: target.flexlib.clone(),
        compiler: flex_compiler::mxmlc::cli::project::CompilerOptions {
            source_path: opts.source_path.clone(),
            library_path: opts.library_path.clone(),
            external_library_path: opts.external_library_path.clone(),
            locale: opts.locale.clone(),
            theme: opts.theme.clone(),
            namespace: opts.namespace.clone(),
            load_config: opts.load_config.clone(),
            include_libraries: opts.include_libraries.clone(),
            runtime_shared_library_path: opts.runtime_shared_library_path.clone(),
            runtime_shared_libraries: opts.runtime_shared_libraries.clone(),
            defines: opts.defines.clone(),
            externs: opts.externs.clone(),
            includes: opts.includes.clone(),
            keep_as3_metadata: opts.keep_as3_metadata.clone(),
            // No TOML key on the flex schema; the CLI spelling
            // rides the compc-filtered CLI segment instead.
            allow_source_path_overlap: None,
            frames: opts
                .frames
                .iter()
                .map(|frame| flex_compiler::mxmlc::cli::project::FrameDef {
                    label: frame.label.clone(),
                    classes: frame.classes.clone(),
                })
                .collect(),
            target_player: opts.target_player.clone(),
            swf_version: opts.swf_version,
            debug: opts.debug,
            optimize: opts.optimize,
            strict: opts.strict,
            accessible: opts.accessible,
            use_network: opts.use_network,
            warnings: opts.warnings,
            show_actionscript_warnings: opts.show_actionscript_warnings,
            show_binding_warnings: opts.show_binding_warnings,
            show_deprecation_warnings: opts.show_deprecation_warnings,
            keep_generated_actionscript: opts.keep_generated_actionscript,
            static_link_runtime_shared_libraries: opts.static_link_runtime_shared_libraries,
            default_size: opts.default_size.clone(),
            default_background_color: opts.default_background_color,
            default_frame_rate: opts.default_frame_rate,
            default_script_limits: opts.default_script_limits.clone(),
            jobs: opts.jobs.clone(),
            benchmark: opts.benchmark,
            // flex-cli surface does not carry this yet (mxmlc-side
            // slice 15 only); absent = config/default layer.
            benchmark_compiler_details: None,
        },
    }
}

/// Flag names `compc` accepts (mirrors the pipeline project's
/// compc filter list, `crates/flex-compiler/src/mxmlc/cli/project/compc.rs`).
const COMPC_FLAGS: &str = "load-config target-player debug compiler.debug strict \
    source-path compiler.source-path library-path compiler.library-path \
    external-library-path compiler.external-library-path locale compiler.locale \
    namespace compiler.namespaces.namespace include-libraries \
    compiler.include-libraries keep-as3-metadata compiler.keep-as3-metadata \
    omit-trace-statements compiler.omit-trace-statements \
    allow-source-path-overlap compiler.allow-source-path-overlap \
    jobs flexlib configname output link-report include-classes include-sources \
    include-namespaces include-resource-bundles include-file directory \
    size-report compute-digest benchmark verbose-stacktraces \
    diagnostics-format diagnostics-output incremental-cache-dir check";

/// Scalar flag names whose project token must drop when the CLI
/// set the same scalar (the compc-subset intersection of the
/// scalar keys: solving `output`/`flexlib` duplication is what
/// the pipeline's `compc_argv_for_target` explicit-set does for
/// its own base argv).
const COMPC_SCALARS: &[&str] = &[
    "flexlib",
    "configname",
    "output",
    "target-player",
    "debug",
    "strict",
];

fn flag_name(token: &str) -> Option<&str> {
    token
        .strip_prefix("--")
        .map(|rest| rest.split('=').next().unwrap_or(rest))
}

/// Full `compc` argv for a library target in project mode: the
/// pipeline's own `compc_argv` for the converted target (compc
/// subset + derived/project output + `-include-classes` root),
/// minus scalar tokens the CLI overrode, plus the compc-filtered
/// CLI segment. Mxmlc-only CLI flags (theme, RSL bindings,
/// defines, `--dump-config`, …) filter out, as in the pipeline.
pub(crate) fn compc_argv_for(
    target: &ResolvedTarget,
    cli_segment: &[String],
    cli_scalars: &HashSet<&'static str>,
) -> Vec<String> {
    let mut argv: Vec<String> =
        flex_compiler::mxmlc::cli::project::compc_argv(&pipeline_target(target))
            .into_iter()
            .filter(|token| {
                !flag_name(token).is_some_and(|name| {
                    COMPC_SCALARS.contains(&name) && cli_scalars.iter().any(|k| *k == name)
                })
            })
            .collect();
    // Note: `cli_scalars` keys are the TOML scalar names, which
    // for the compc subset spell identically to the flag names
    // above (`target-player`, `debug`, `strict`, `flexlib`,
    // `configname`, `output`).
    argv.extend(
        cli_segment
            .iter()
            .filter(|token| {
                flag_name(token)
                    .is_some_and(|name| COMPC_FLAGS.split_whitespace().any(|f| f == name))
            })
            .cloned(),
    );
    argv
}
