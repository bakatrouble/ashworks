//! Port-only `--watch` mode (of the watch/server gap;
//! , "Watch mode").
//!
//! Contract: the first compile is exactly the non-watch run (same
//! stdout/stderr; the process exit code is only observable at the
//! end). The process then stays alive, polling the watched inputs,
//! and recompiles on change, printing each iteration's compile
//! output in the normal format. The `Loading configuration file`
//! lines and early validations print once, before iteration 1;
//! rebuilds print only what one compile prints. On SIGINT/SIGTERM
//! the loop exits with the *last compile's* exit code (a pending,
//! not-yet-started rebuild is abandoned). Parse/usage errors and
//! composition rejections behave exactly like non-watch errors
//! (StartMessage + `command line: Error:` + help suffix, exit 1)
//! and never enter the loop.
//!
//! The polling/snapshot/debounce/signals engine lives in
//! `ash_driver::watch` (shared with `compc` since
//! watch); this module owns the mxmlc-side watched set
//! (target plus resolved source-path directories), exclusions,
//! and composition rules. With `--incremental-cache-dir` every
//! rebuild goes through the existing cache hook; without it,
//! rebuilds are full compiles.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_config::{FlexConfig, TokenContext};
use ash_driver::structdiag::DiagnosticsFormat;
use ash_driver::watch::{WatchSpec, absolutize_lexical, run_watch};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::{CompileRequest, compile_target, derived_output};
use super::driver_typed::{DiagnosticCollector, collect_block};
use crate::mxmlc::staging::config::parse_extra_config_files;

/// Reference-shaped usage rejection: StartMessage on stdout, one
/// `command line: Error:` line plus the help suffix on stderr,
/// exit 1. Shared with project mode (`--watch` + `--project`).
pub(crate) fn reject(
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    message: &str,
    records: Option<&DiagnosticCollector>,
) -> ExitCode {
    let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
        .with_code(ReportedCode::Usage);
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
    collect_block(records, &block);
    ExitCode::from(1)
}

/// Composition rules for `--watch` (checked before any config load
/// or compile; see the doc's composition table). `--project` is
/// rejected earlier, in project mode, because project handling
/// intercepts the invocation before the driver runs.
pub(crate) fn validate_watch_composition(
    parsed: &MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(), ExitCode> {
    match composition_message(parsed, true) {
        Some(message) => Err(reject(stdout, stderr, message, records)),
        None => Ok(()),
    }
}

/// Composition rules for project-mode `--watch`: same
/// rejections as single-target watch, except the file-spec count
/// rule flips — project mode legitimately runs with zero CLI
/// file-specs (every `[[target]]`) or one (its target inherits
/// project options); more than one stays a usage error because
/// the project runner's file-spec path compiles only the first.
pub(crate) fn validate_project_watch_composition(
    parsed: &MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(), ExitCode> {
    match composition_message(parsed, false) {
        Some(message) => Err(reject(stdout, stderr, message, records)),
        None => Ok(()),
    }
}

/// First composition violation, if any. `exactly_one_file_spec`
/// selects the single-target count rule (`!= 1` rejected) over
/// the project rule (`> 1` rejected, zero allowed).
fn composition_message(parsed: &MxmlcArgs, exactly_one_file_spec: bool) -> Option<&'static str> {
    let format = DiagnosticsFormat::from_flag(parsed.diagnostics.diagnostics_format.as_deref());
    let bad_count = if exactly_one_file_spec {
        parsed.file_specs.len() != 1
    } else {
        parsed.file_specs.len() > 1
    };
    if parsed.is_check_mode() {
        Some("--watch may not be combined with --check")
    } else if parsed.output_extras.dump_config.is_some() {
        Some("--watch may not be combined with -dump-config")
    } else if !parsed.output_extras.target.is_empty() {
        Some("--watch may not be combined with --target")
    } else if bad_count {
        Some("--watch requires exactly one file-spec")
    } else if format.is_structured() {
        Some("--watch may not be used with structured diagnostics (-diagnostics-format json/sarif)")
    } else {
        None
    }
}

/// Compile once, then poll-and-rebuild until SIGINT/SIGTERM.
/// Config and flags are fixed for the process lifetime (the
/// config loaded by the driver is reused every iteration); the
/// spec closure re-derives the watched directories from that
/// fixed config at each baseline refresh (watch), which
/// is a no-op here by construction — single-target source-path
/// resolution has no re-read input. Only contents change.
pub(crate) fn run_watch_loop(
    parsed: &MxmlcArgs,
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let target = parsed.file_specs.first().map_or("", String::as_str);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let request = make_request(target, config, tokens, parsed, config_texts, config_paths);
    let mut exclude_files = vec![PathBuf::from(derived_output(&request))];
    if let Some(report) = &parsed.output_extras.link_report {
        exclude_files.push((*report).clone());
    }
    let mut exclude_dirs: Vec<PathBuf> = Vec::new();
    if let Some(cache) = &parsed.compiler.incremental_cache_dir {
        exclude_dirs.push(PathBuf::from(cache));
    }
    run_watch(
        || WatchSpec {
            dirs: watched_dirs(
                parsed,
                config,
                config_texts,
                config_paths,
                tokens,
                target,
                &cwd,
            ),
            files: vec![PathBuf::from(target)],
            exclude_files: exclude_files.clone(),
            exclude_dirs: exclude_dirs.clone(),
        },
        || compile_target(&request, stdout, stderr),
    )
}

fn make_request<'a>(
    target: &'a str,
    config: &'a FlexConfig,
    tokens: &'a TokenContext,
    parsed: &'a MxmlcArgs,
    config_texts: &'a [String],
    config_paths: &'a [String],
) -> CompileRequest<'a> {
    CompileRequest {
        target,
        config,
        tokens,
        args: parsed,
        config_texts,
        config_paths,
        link_report: parsed.output_extras.link_report.as_deref(),
        output_override: None,
        ignore_shared_output: false,
        shared: None,
        sink: None,
        overlays: None,
        progress: None,
        records: None,
    }
}

/// Resolved source-path directories for the target, minus
/// flexlib-internal directories (SDK trees are rebuilt by the SDK
/// build, not by editing them under this watcher; the target's own
/// parent is always kept, even inside a flexlib).
fn watched_dirs(
    parsed: &MxmlcArgs,
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    target: &str,
    cwd: &Path,
) -> Vec<PathBuf> {
    let pairs: Vec<(&str, Option<&str>)> = config_texts
        .iter()
        .zip(config_paths.iter())
        .map(|(text, path)| (text.as_str(), Some(path.as_str())))
        .collect();
    let extra = parse_extra_config_files(&pairs);
    let locales = config.compiler.locale.value.clone();
    let source_path = super::stage_roots::build_source_path(
        target,
        parsed,
        &extra,
        tokens,
        &locales,
        config.compiler.allow_source_path_overlap.value,
    );
    let flexlib_abs = absolutize_lexical(cwd, Path::new(&tokens.flexlib));
    let parent = Path::new(target).parent().unwrap_or_else(|| Path::new("."));
    let parent_abs = absolutize_lexical(cwd, parent);
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in &source_path.directories {
        let path = PathBuf::from(dir);
        let abs = absolutize_lexical(cwd, &path);
        if abs != parent_abs && abs.starts_with(&flexlib_abs) {
            continue;
        }
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}
