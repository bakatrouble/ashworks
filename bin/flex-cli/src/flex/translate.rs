//! Translation from the modern `flex` surface to the exact argv the
//! `mxmlc` pipeline (`flex_compiler::mxmlc::cli::run`) consumes.
//!
//! General rules only, no per-flag behaviour beyond the mapping in
//! `docs/workflow/modern-cli.md`:
//!
//! - every value flag is emitted in `--flag=value` form (the form
//!   the pipeline's own project mode generates), so values starting
//!   with `-` or containing `=` survive intact;
//! - repeatable flags keep argv order, one emitted flag per use;
//! - flags are emitted in a fixed canonical order before any
//!   `--target` specs and positional targets (the pipeline rejects
//!   a positional/`--target` mix itself, with its own diagnostic);
//! - `check` adds `--check`; `build` never does;
//! - `dump-config` emits `--dump-config=<file>` in the `--output`
//!   slot (its `-o` names the dump file, not a SWF) and otherwise
//!   forwards like `build`, so the dump-then-proceed pipeline
//!   behaviour is inherited unchanged;
//! - `completions` has no pipeline argv: [`crate::flex::run`] generates
//!   the script from the live clap `Command` and this module never
//!   delegates it;
//! - `convert-config` delegates to the pipeline's port-only
//!   `--convert-config` mode (its argv trigger), emitting only
//!   the flags that mode accepts;
//! - `--no-project` is a `flex`-layer flag and is never emitted
//!   (project handling lives in [`crate::flex::project`], which uses
//!   [`segment_argv`] for its CLI segment);
//! - a positional target starting with `-` is shielded behind `--`.

use super::args::{Command, CommonArgs};
use super::compiler_flags::CompilerFlags;
use super::config_args::{MovieDefaults, OutputScalars, SwcLists, SwcRslRemainder};

/// Translate a parsed `flex` command into the `mxmlc` argv (without
/// the program name) that [`crate::flex::run`] forwards to the pipeline.
#[must_use]
pub fn command_argv(command: &Command) -> Vec<String> {
    match command {
        Command::Build(args) => argv_for(
            &args.common,
            args.output.output.as_deref(),
            None,
            false,
            &args.targets,
        ),
        Command::Check(args) => argv_for(&args.common, None, None, true, &args.targets),
        Command::DumpConfig(args) => {
            argv_for(&args.common, None, Some(&args.output), false, &args.targets)
        }
        // `completions` is generated from the live `Command` by
        // `crate::flex::run`; it never reaches the pipeline, so it has
        // no argv here (`crate::flex::translate` rejects it instead).
        // `fmt`/`lint` delegate to the format/lint library runners
        // in `crate::flex::run` and likewise have no pipeline argv.
        Command::Completions(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Digest(_)
        | Command::Font(_)
        | Command::Deps(_)
        | Command::Locale(_)
        | Command::Asc(_)
        | Command::Doc(_)
        | Command::Debug(_) => Vec::new(),
        Command::Library(args) => super::library_translate::library_argv(args),
        Command::ConvertConfig(cfg) => {
            let mut argv: Vec<String> = Vec::new();
            for value in &cfg.convert_config {
                argv.push(format!("--convert-config={value}"));
            }
            if let Some(output) = &cfg.output {
                argv.push(format!("--output={output}"));
            }
            if let Some(main) = &cfg.convert_main {
                argv.push(format!("--convert-main={main}"));
            }
            if let Some(kind) = &cfg.convert_kind {
                argv.push(format!("--convert-kind={kind}"));
            }
            if let Some(flexlib) = &cfg.flexlib {
                argv.push(format!("--flexlib={flexlib}"));
            }
            argv
        }
    }
}

/// The CLI segment of a pipeline subcommand: every flag token
/// except `--project`, `--target` specs and positional targets
/// (the project layer in [`crate::flex::project`] consumes those
/// itself and appends this segment per target). Order matches
/// [`command_argv`]'s flag prefix exactly, output/dump slot and
/// `--check` included.
pub(crate) fn segment_argv(command: &Command) -> Vec<String> {
    match command {
        Command::Build(args) => segment_for(
            &args.common,
            args.output.output.as_deref(),
            None,
            false,
            false,
        ),
        Command::Check(args) => segment_for(&args.common, None, None, true, false),
        Command::DumpConfig(args) => {
            segment_for(&args.common, None, Some(&args.output), false, false)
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
        | Command::Debug(_) => Vec::new(),
    }
}

fn segment_for(
    common: &CommonArgs,
    output: Option<&str>,
    dump_config: Option<&str>,
    check: bool,
    include_project: bool,
) -> Vec<String> {
    let mut argv = head_argv(common, include_project);
    if let Some(output) = output {
        argv.push(format!("--output={output}"));
    }
    if let Some(dump_config) = dump_config {
        argv.push(format!("--dump-config={dump_config}"));
    }
    argv.extend(tail_argv(common));
    if check {
        argv.push("--check".to_string());
    }
    argv
}

/// Build the pipeline argv for one subcommand shape. `output` is
/// the build SWF output and `dump_config` the dump-config dump
/// file; subcommands set at most one of them.
fn argv_for(
    common: &CommonArgs,
    output: Option<&str>,
    dump_config: Option<&str>,
    check: bool,
    targets: &[String],
) -> Vec<String> {
    let mut argv = segment_for(common, output, dump_config, check, true);
    for value in &common.remainder.target {
        argv.push(format!("--target={value}"));
    }
    if targets.iter().any(|t| t.starts_with('-')) {
        argv.push("--".to_string());
    }
    argv.extend(targets.iter().cloned());
    argv
}

/// Invocation head in canonical order: `--load-config` tokens,
/// then `--project` (only when `include_project`), then the
/// flexlib/configname tokens.
fn head_argv(common: &CommonArgs, include_project: bool) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    for value in &common.invocation.load_config {
        argv.push(format!("--load-config={value}"));
    }
    if include_project && let Some(project) = &common.invocation.project {
        argv.push(format!("--project={project}"));
    }
    if let Some(flexlib) = &common.tokens.flexlib {
        argv.push(format!("--flexlib={flexlib}"));
    }
    let configname = common
        .tokens
        .configname
        .as_deref()
        .or_else(|| common.invocation.air.then_some("air"));
    if let Some(configname) = configname {
        argv.push(format!("--configname={configname}"));
    }
    argv
}

/// Everything after the output/dump slot in canonical order:
/// target-player, booleans (debug toggles, then the compiler
/// flags), paths, SWC lists, the SWC/RSL remainder, movie
/// defaults, output scalars and the diagnostics flags.
fn tail_argv(common: &CommonArgs) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    if let Some(version) = &common.target_player.target_player {
        argv.push(format!("--target-player={version}"));
    }
    push_bool(&mut argv, "debug", common.toggles.debug);
    push_bool(&mut argv, "optimize", common.toggles.optimize);
    push_bool(&mut argv, "strict", common.toggles.strict);
    push_compiler_flags(&mut argv, &common.compiler_flags);
    push_paths(&mut argv, common);
    push_swc_lists(&mut argv, &common.swc_lists);
    push_swc_remainder(&mut argv, &common.swc_remainder);
    push_defaults(&mut argv, &common.movie_defaults, &common.output_scalars);
    let format = common
        .diagnostics
        .diagnostics_format
        .as_deref()
        .or_else(|| common.remainder.json.then_some("json"));
    if let Some(format) = format {
        argv.push(format!("--diagnostics-format={format}"));
    }
    if let Some(path) = &common.remainder.diagnostics_output {
        argv.push(format!("--diagnostics-output={path}"));
    }
    argv
}

/// Emit the compiler-flag group in canonical order (after the
/// debug/optimize/strict toggles): the GNU leaf spellings the
/// pipeline defines as aliases, `--compiler.allow-source-path-overlap`
/// for the dotted-only field, one `--compiler.define=<v>` per
/// `--define` use (argv order), then `--jobs`/incremental-cache-dir.
fn push_compiler_flags(argv: &mut Vec<String>, flags: &CompilerFlags) {
    push_bool(argv, "accessible", flags.accessible);
    push_bool(argv, "as3", flags.as3);
    push_bool(argv, "es", flags.es);
    push_bool(argv, "warnings", flags.warnings);
    push_bool(
        argv,
        "keep-generated-actionscript",
        flags.keep_generated_actionscript,
    );
    push_bool(
        argv,
        "show-actionscript-warnings",
        flags.show_actionscript_warnings,
    );
    push_bool(argv, "show-binding-warnings", flags.show_binding_warnings);
    push_bool(
        argv,
        "show-deprecation-warnings",
        flags.show_deprecation_warnings,
    );
    push_bool(argv, "omit-trace-statements", flags.omit_trace_statements);
    push_bool(
        argv,
        "compiler.allow-source-path-overlap",
        flags.allow_source_path_overlap,
    );
    for value in &flags.define {
        argv.push(format!("--compiler.define={value}"));
    }
    for value in &flags.keep_as3_metadata {
        argv.push(format!("--compiler.keep-as3-metadata={value}"));
    }
    if let Some(value) = &flags.jobs {
        argv.push(format!("--jobs={value}"));
    }
    if let Some(value) = &flags.incremental_cache_dir {
        argv.push(format!("--incremental-cache-dir={value}"));
    }
    push_bool(argv, "generate-frame-loader", flags.generate_frame_loader);
    if let Some(value) = &flags.tools_locale {
        argv.push(format!("--tools-locale={value}"));
    }
    if let Some(value) = &flags.projector {
        argv.push(format!("--projector={value}"));
    }
    if let Some(value) = &flags.raw_metadata {
        argv.push(format!("--raw-metadata={value}"));
    }
}

/// Emit the path-list flags in canonical order: source-path,
/// library-path, external-library-path (translated to the
/// pipeline's dotted canonical forms), then locale, theme and
/// namespace forwarded prefix-less — one `--flag=value` per use,
/// in argv order.
fn push_paths(argv: &mut Vec<String>, common: &CommonArgs) {
    let paths = &common.paths;
    for value in &paths.source_path {
        argv.push(format!("--source-path={value}"));
    }
    for value in &paths.library_path {
        argv.push(format!("--compiler.library-path={value}"));
    }
    for value in &paths.external_library_path {
        argv.push(format!("--compiler.external-library-path={value}"));
    }
    for value in &paths.locale {
        argv.push(format!("--locale={value}"));
    }
    for value in &paths.theme {
        argv.push(format!("--theme={value}"));
    }
    for value in &paths.namespace {
        argv.push(format!("--namespace={value}"));
    }
}

/// Emit the SWC/RSL list flags in canonical order: externs,
/// includes, include-libraries (translated to the pipeline's
/// dotted compat spelling), include-resource-bundles,
/// runtime-shared-library-path(s) and rsl-domain forwarded
/// prefix-less — one `--flag=value` per use, in argv order.
fn push_swc_lists(argv: &mut Vec<String>, lists: &SwcLists) {
    for value in &lists.externs {
        argv.push(format!("--externs={value}"));
    }
    for value in &lists.includes {
        argv.push(format!("--includes={value}"));
    }
    for value in &lists.include_libraries {
        argv.push(format!("--compiler.include-libraries={value}"));
    }
    for value in &lists.include_resource_bundles {
        argv.push(format!("--include-resource-bundles={value}"));
    }
    for value in &lists.runtime_shared_library_path {
        argv.push(format!("--runtime-shared-library-path={value}"));
    }
    for value in &lists.runtime_shared_libraries {
        argv.push(format!("--runtime-shared-libraries={value}"));
    }
    for value in &lists.rsl_domain {
        argv.push(format!("--rsl-domain={value}"));
    }
}

/// Emit the SWC/RSL remainder flags in canonical order:
/// `static-link-runtime-shared-libraries`,
/// `include-inheritance-dependencies-only`, `benchmark`
/// (tri-state bools, bare means `true`, value needs `=`) and
/// the scalar `resource-bundle-list`, all forwarded
/// prefix-less — the shapes mirror `mxmlc`'s `SwcRsl`
/// fields exactly.
fn push_swc_remainder(argv: &mut Vec<String>, remainder: &SwcRslRemainder) {
    push_bool(
        argv,
        "static-link-runtime-shared-libraries",
        remainder.static_link_runtime_shared_libraries,
    );
    push_bool(
        argv,
        "include-inheritance-dependencies-only",
        remainder.include_inheritance_dependencies_only,
    );
    push_bool(argv, "benchmark", remainder.benchmark);
    if let Some(value) = &remainder.resource_bundle_list {
        argv.push(format!("--resource-bundle-list={value}"));
    }
}

/// Emit the movie-default and output-scalar flags in canonical
/// order: `use-network`, `default-size`,
/// `default-background-color`, `default-script-limits`,
/// `default-frame-rate`, `swf-version`, `link-report`. Scalar
/// values forward verbatim; the pair-valued defaults are
/// comma-joined into the single-token `=` form (the pipeline
/// flattens comma/space pieces and requires exactly two, so
/// space, comma, duplicate-append and greedy-eating forms all
/// land on the identical piece sequence).
fn push_defaults(argv: &mut Vec<String>, defaults: &MovieDefaults, scalars: &OutputScalars) {
    push_bool(argv, "use-network", defaults.use_network);
    push_pair(argv, "default-size", defaults.default_size.as_deref());
    if let Some(value) = &defaults.default_background_color {
        argv.push(format!("--default-background-color={value}"));
    }
    push_pair(
        argv,
        "default-script-limits",
        defaults.default_script_limits.as_deref(),
    );
    if let Some(value) = &defaults.default_frame_rate {
        argv.push(format!("--default-frame-rate={value}"));
    }
    if let Some(value) = &scalars.swf_version {
        argv.push(format!("--swf-version={value}"));
    }
    if let Some(value) = &scalars.link_report {
        argv.push(format!("--link-report={value}"));
    }
}

fn push_pair(argv: &mut Vec<String>, name: &str, values: Option<&[String]>) {
    if let Some(values) = values {
        argv.push(format!("--{name}={}", values.join(",")));
    }
}

fn push_bool(argv: &mut Vec<String>, name: &str, value: Option<bool>) {
    if let Some(value) = value {
        argv.push(format!("--{name}={value}"));
    }
}
