//! The one-shot compile runs: typed [`crate::compile`],
//! [`crate::compile_typed`], and the argv-level
//! [`crate::compile_argv`] seam. `compile_argv` is an adapter over
//! the typed core (front-end parse, then `compile_typed`); only
//! the front-end modes (`--project`, `--convert-config`, watch,
//! targetless invocations) delegate to the legacy argv entry,
//! whose behavior they own. Both capture the pipeline's
//! stdout/stderr, recover the numeric exit code, and (on success)
//! read back the output bytes the pipeline wrote — no stubbed
//! success path. Unbounded modes (watch) are out of contract
//! here: they never terminate and need live writers, so they stay
//! on the direct `cli::run` entries.
//!
//! Emission split: `compile_typed` captures
//! primary artifacts in memory through the driver sink seam and
//! writes nothing; this facade's `compile`/`compile_argv` keep
//! the legacy on-disk writes (their consumers read the files)
//! and recover bytes from those files.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::compc::args::CompcInvocation;
use crate::compc::help::start_message;
use crate::compc::help::version_string;
use crate::compile_api::{CompileConfig, CompileRequest, CompileResult, compile_typed_disk};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedRecord, ReportedSeverity};

use crate::diagnostics::{Diagnostic, Diagnostics};
use crate::mxmlc::cli::driver::parse_command_line;
use crate::mxmlc::cli::driver_typed::DiagnosticCollector;
use crate::mxmlc::cli::early_exit::early_exit;
use crate::mxmlc::cli::extract_plus_tokens;
use crate::mxmlc::cli::help::HELP_SUFFIX;
use crate::mxmlc::cli::help::start_message as help_start_message;
use crate::mxmlc::cli::run_with_records as run_app_records;
use crate::project::{Project, TargetKind};

/// Successful compile result: the written output plus everything the
/// pipeline printed (warnings live in `diagnostics`; errors cannot
/// occur on `Ok`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompileOutput {
    /// Where the output was written (derived when the project or argv
    /// left it implicit and it could be recovered); `None` when the
    /// pipeline wrote somewhere the facade cannot know (e.g. output
    /// named only inside a config file).
    pub output_path: Option<PathBuf>,
    /// Exact bytes of the output file (the `library.swf` payload for
    /// library directory output). Empty in check mode.
    pub bytes: Vec<u8>,
    /// Warnings captured from the successful run, in emission order.
    pub diagnostics: Vec<Diagnostic>,
    /// Verbatim captured stdout (Loading lines, progress, banner).
    pub stdout: String,
    /// Verbatim captured stderr (warnings; the raw text the CLI
    /// printed, preserved so delegating CLIs re-emit it byte-identically).
    pub stderr: String,
    /// Whether this was a `--check` run (no writes performed).
    pub check_only: bool,
}

impl From<CompileResult> for CompileOutput {
    fn from(result: CompileResult) -> Self {
        let primary = result.artifacts.first();
        Self {
            output_path: primary.and_then(|a| a.path.clone()),
            bytes: primary.map_or_else(Vec::new, |a| a.bytes.clone()),
            diagnostics: result.diagnostics,
            stdout: result.stdout,
            stderr: result.stderr,
            check_only: result.check_only,
        }
    }
}

/// Recover the numeric status from an `ExitCode` (no public accessor).
/// Equality against `ExitCode::from(n)` is by the wrapped status on
/// this toolchain; the fallback is unreachable in practice and keeps
/// failure-safety (a non-zero code) if that ever changes.
pub(crate) fn exit_code_of(code: ExitCode) -> u8 {
    for n in 0..=255_u8 {
        if code == ExitCode::from(n) {
            return n;
        }
    }
    1
}

/// Run one legacy pipeline invocation with in-memory writers.
fn run_capture(kind: TargetKind, argv: &[String]) -> (u8, String, String, Vec<ReportedRecord>) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let records = DiagnosticCollector::new();
    let code = match kind {
        TargetKind::Application => run_app_records(argv, &mut stdout, &mut stderr, &records),
        TargetKind::Library => {
            crate::compc::run_with_records(argv, &mut stdout, &mut stderr, &records)
        }
    };
    (exit_code_of(code), stdout, stderr, records.take())
}

/// Read the bytes a successful pipeline run wrote at `path` (a
/// directory output reads its `library.swf` payload, the SWC tree
/// member `compc` guarantees).
pub(crate) fn read_output_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let file = if path.is_dir() {
        path.join("library.swf")
    } else {
        path.to_path_buf()
    };
    std::fs::read(&file).map_err(|e| format!("cannot read output '{}': {e}", file.display()))
}

/// Compile a typed [`Project`] end-to-end through the real pipelines.
///
/// Projects using the `extra_args` escape hatch (or library
/// toggles compc's argv grammar rejects) compile through
/// [`compile_argv`] on the argv [`Project::argv`] builds; all
/// other projects build pipeline groups directly and run the
/// typed core ([`compile_typed`]).
///
/// # Errors
///
/// Returns [`Diagnostics`] with the parsed records, raw captured
/// stdout/stderr, and the numeric exit code on any non-zero pipeline
/// exit, on structural project misuse (before compiling), or when a
/// reported success left no readable output.
pub fn compile(project: &Project) -> Result<CompileOutput, Diagnostics> {
    project.validate()?;
    let typed_ok = project.extra_args.is_empty()
        && !(project.kind == TargetKind::Library && project.library_unsupported_toggles());
    if typed_ok {
        let req = CompileRequest::from_project(project);
        return compile_typed_disk(&req).map(CompileOutput::from);
    }
    compile_argv(&project.argv(), project.kind)
}

/// Compile via raw pipeline argv (the seam for existing argv
/// consumers such as `ashworks`). Ordinary invocations parse to
/// groups and run the typed core; the front-end modes
/// (`--project` project resolution, `--convert-config`, watch,
/// targetless invocations) delegate to the legacy argv entry
/// unchanged. Output bytes are recovered from the parsed groups
/// (including the derived `<main>.swf` when `-output` is absent);
/// delegating invocations keep the argv-scan recovery.
///
/// # Errors
///
/// Same [`Diagnostics`] contract as [`compile`].
pub fn compile_argv(argv: &[String], kind: TargetKind) -> Result<CompileOutput, Diagnostics> {
    match kind {
        TargetKind::Application => compile_argv_app(argv),
        TargetKind::Library => compile_argv_lib(argv),
    }
}

/// Application argv adapter: `+token` pre-scan, driver parse,
/// early exits, then the typed core (front-end modes delegate).
fn compile_argv_app(argv: &[String]) -> Result<CompileOutput, Diagnostics> {
    let (filtered, custom_tokens) = match extract_plus_tokens(argv) {
        Ok(pair) => pair,
        Err(name) => {
            let block = DiagnosticBlock::file_line(
                "command line",
                ReportedSeverity::Error,
                format!("no value provided for token '{name}'"),
            )
            .with_code(ReportedCode::Usage);
            let stdout = help_start_message();
            let stderr = format!("{}\n{HELP_SUFFIX}", block.render());
            let record = block.into_record();
            return Err(Diagnostics::from_records(1, stdout, stderr, &[record]));
        }
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    let append = filtered.iter().any(|a| a.contains("load-config+="));
    let normalized = ash_config::normalize::normalize_java_flags(&filtered);
    let parse_records = DiagnosticCollector::new();
    let parsed = match parse_command_line(
        normalized,
        append,
        &mut stdout,
        &mut stderr,
        Some(&parse_records),
    ) {
        Ok(parsed) => parsed,
        Err(code) => {
            return Err(Diagnostics::from_records(
                exit_code_of(code),
                stdout,
                stderr,
                &parse_records.take(),
            ));
        }
    };
    if let Some(code) = early_exit(&parsed, &filtered, &mut stdout) {
        return finish_argv(argv, exit_code_of(code), stdout, stderr, &[]);
    }
    let front_end_mode = !parsed.invocation.convert_config.is_empty()
        || parsed.invocation.project.is_some()
        || parsed.is_watch_mode()
        || (parsed.file_specs.is_empty() && parsed.output_extras.target.is_empty());
    if front_end_mode {
        let (code, out, err, records) = run_capture(TargetKind::Application, argv);
        return finish_argv(argv, code, out, err, &records);
    }
    let locale_scan = ash_config::normalize::scan_locale_occurrences(&filtered);
    let req = CompileRequest {
        config: CompileConfig::Application(parsed),
        custom_tokens,
        locale_occurrences: Some(locale_scan),
        source_overlays: Vec::new(),
        progress: crate::ProgressSink::default(),
    };
    compile_typed_disk(&req).map(CompileOutput::from)
}

/// Library argv adapter: compc parse, version/help exits, watch
/// delegation, then the typed core.
fn compile_argv_lib(argv: &[String]) -> Result<CompileOutput, Diagnostics> {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let parsed_args = match CompcInvocation::parse(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            stdout.push_str(&start_message());
            stderr.push_str(&error.line);
            return Err(Diagnostics::from_records(
                1,
                stdout,
                stderr,
                std::slice::from_ref(error.record()),
            ));
        }
    };
    if parsed_args.version {
        stdout.push_str(&version_string());
        return finish_argv(argv, 0, stdout, stderr, &[]);
    }
    if parsed_args.help {
        stdout.push_str(&start_message());
        return finish_argv(argv, 0, stdout, stderr, &[]);
    }
    if parsed_args.is_watch_mode() {
        let (code, out, err, records) = run_capture(TargetKind::Library, argv);
        return finish_argv(argv, code, out, err, &records);
    }
    let req = CompileRequest::library(parsed_args);
    compile_typed_disk(&req).map(CompileOutput::from)
}

/// Shape one captured legacy argv run into the facade result
/// (exit-code rule, diagnostics parse, output scan/read-back).
fn finish_argv(
    argv: &[String],
    exit_code: u8,
    stdout: String,
    stderr: String,
    records: &[ReportedRecord],
) -> Result<CompileOutput, Diagnostics> {
    if exit_code != 0 {
        return Err(Diagnostics::from_records(
            exit_code, stdout, stderr, records,
        ));
    }
    let check_only = argv
        .iter()
        .any(|arg| arg == "--check" || arg == "-check" || arg.starts_with("--check="));
    let output_path = scan_output_path(argv);
    let diagnostics: Vec<Diagnostic> = Diagnostics::records_from_records(records);
    let bytes = if check_only {
        Vec::new()
    } else {
        output_path
            .as_deref()
            .and_then(|path| read_output_bytes(path).ok())
            .unwrap_or_default()
    };
    Ok(CompileOutput {
        output_path,
        bytes,
        diagnostics,
        stdout,
        stderr,
        check_only,
    })
}

/// Recover `--output`/`-output`/`-o` values from argv (`=` and
/// separate-arg forms; the attached `-o<path>` form is deliberately
/// not guessed, since it collides with long-flag prefixes).
fn scan_output_path(argv: &[String]) -> Option<PathBuf> {
    let mut iter = argv.iter().peekable();
    while let Some(arg) = iter.next() {
        for flag in ["--output=", "-output=", "-o="] {
            if let Some(value) = arg.strip_prefix(flag)
                && !value.is_empty()
            {
                return Some(PathBuf::from(value));
            }
        }
        if (arg == "--output" || arg == "-output" || arg == "-o")
            && let Some(value) = iter.next()
        {
            return Some(PathBuf::from(value));
        }
    }
    None
}
