//! `compc`: `bin/compc` equivalent — argument parsing, `flexlib`
//! resolution, `flex-config.xml` layering, root/namespace resolution and the
//! reference export diagnostics.
//!
//! The library compile (`SwcAPI.exportSwc`) lives in [`library`]; this
//! module only wires the phases and owns the exit-code contract. Error text
//! mirrors the binary SDK 4.16.1 diagnostics.

pub mod arg_defs;
pub mod args;
pub mod assets;
pub mod config;
pub mod deps;
pub(crate) mod error;
pub mod help;
pub(crate) mod jobs_flag;
pub mod library;
pub mod order;
pub mod output;
pub mod roots;
pub(crate) mod watch;

use std::process::ExitCode;

use ash_driver::structdiag::render::emit_structured_with_records;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

/// `bin/acompc` equivalent: the reference launcher execs
/// `compc +configname=air "$@"`, so AIR library compiles load
/// `${flexlib}/air-config.xml`. A user-supplied configname wins
/// (Java token buffer, last set wins), mirroring `amxmlc`'s
/// injection rule in `mxmlc`.
pub fn run_air(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    if ash_config::normalize::has_configname_token(raw) {
        return run(raw, stdout, stderr);
    }
    let mut argv: Vec<String> = Vec::with_capacity(raw.len() + 1);
    argv.push("+configname=air".to_string());
    argv.extend(raw.iter().cloned());
    run(&argv, stdout, stderr)
}

/// Run one `compc` invocation writing to the given streams.
pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let collector = DiagnosticCollector::new();
    run_with_records(raw, stdout, stderr, &collector)
}

/// [`run`] collecting every typed diagnostic record this invocation
/// emits, in stderr order.
pub(crate) fn run_with_records(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    outer: &DiagnosticCollector,
) -> ExitCode {
    let local = DiagnosticCollector::new();
    let code = run_collect(raw, stdout, stderr, &local);
    outer.extend(local.take());
    code
}

fn run_collect(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> ExitCode {
    let args = match args::CompcInvocation::parse(raw) {
        Ok(args) => args,
        Err(error) => {
            let _ = write!(stdout, "{}", help::start_message());
            let _ = write!(stderr, "{}", error.line);
            records.extend(vec![error.record().clone()]);
            return ExitCode::from(1);
        }
    };
    if args.version {
        let _ = write!(stdout, "{}", help::version_string());
        return ExitCode::SUCCESS;
    }
    if args.help {
        let _ = write!(stdout, "{}", help::start_message());
        return ExitCode::SUCCESS;
    }
    // Structured diagnostics: same capture seam as `mxmlc` (stderr is
    // the one collection point; text mode never wraps the writer).
    let format =
        ash_driver::structdiag::DiagnosticsFormat::from_flag(args.diagnostics_format.as_deref());
    let (code, captured) = ash_driver::structdiag::run_maybe_captured(format, stderr, |err| {
        run_parsed(&args, None, None, Some(records), stdout, err)
    });
    if captured.is_some() {
        emit_structured_with_records(
            format,
            "compc",
            env!("CARGO_PKG_VERSION"),
            &records.snapshot(),
            args.diagnostics_output.as_deref().map(std::path::Path::new),
            stdout,
            stderr,
        );
    }
    code
}

/// Typed-entry body: the structured-diagnostics wrap
/// plus [`run_parsed`], minus argv parsing and the version/help
/// early exits (the facade rejects those before calling).
/// `sink` captures the primary output in memory;
/// `None` keeps the legacy disk writes.
pub(crate) fn run_parsed_typed(
    args: &args::CompcInvocation,
    sink: Option<&crate::compile_api::ArtifactSink>,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    records: Option<&DiagnosticCollector>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let format =
        ash_driver::structdiag::DiagnosticsFormat::from_flag(args.diagnostics_format.as_deref());
    let local = DiagnosticCollector::new();
    let collector = records.unwrap_or(&local);
    let (code, captured) = ash_driver::structdiag::run_maybe_captured(format, stderr, |err| {
        run_parsed(args, sink, progress, Some(collector), stdout, err)
    });
    if captured.is_some() {
        emit_structured_with_records(
            format,
            "compc",
            env!("CARGO_PKG_VERSION"),
            &collector.snapshot(),
            args.diagnostics_output.as_deref().map(std::path::Path::new),
            stdout,
            stderr,
        );
    }
    code
}

/// Post-parse body, split out of [`run`] so structured mode can wrap
/// `stderr` once.
fn run_parsed(
    args: &args::CompcInvocation,
    sink: Option<&crate::compile_api::ArtifactSink>,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    records: Option<&DiagnosticCollector>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Watch composition is a usage error: reject before any config
    // load or compile, exactly like other command-line errors.
    if args.is_watch_mode()
        && let Err(code) = watch::validate_watch_composition(args, stdout, stderr, records)
    {
        return code;
    }
    let tokens = config::token_context(args);
    let Ok(config) = config::resolve_recorded(args, &tokens, stdout, stderr, records) else {
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{}", help::HELP_SUFFIX);
        return ExitCode::from(1);
    };
    // Port-only `-jobs` validation mirrors `mxmlc`'s commit-phase
    // `validate_cli` (`check_jobs`): the config layers have loaded
    // (`Loading …` already printed), and version/help already
    // exited in [`run`]. Failures take the StartMessage +
    // reference-shaped line + help-suffix shape, exit 1.
    if let Some(body) = args.jobs.as_deref().and_then(jobs_flag::jobs_error) {
        let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, body)
            .with_code(ReportedCode::Usage);
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{}\n{}", block.render(), help::HELP_SUFFIX);
        collect_block(records, &block);
        return ExitCode::from(1);
    }
    // `output` is a required configuration variable for compc.
    if args.output.is_none() {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            "configuration variable 'output' was not set",
        )
        .with_code(ReportedCode::Config);
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{}\n{}", block.render(), help::HELP_SUFFIX);
        collect_block(records, &block);
        return ExitCode::from(1);
    }
    // `CompcConfiguration.validateSwcInputs`: no classes, sources,
    // namespaces, include-libraries, include-files or bundles.
    if args.include_sources.is_empty()
        && args.include_classes.is_empty()
        && args.include_namespaces.is_empty()
        && args.include_libraries.is_empty()
        && args.include_files.is_empty()
        && args.include_resource_bundles.is_empty()
    {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            "nothing was specified to be included in the library",
        )
        .with_code(ReportedCode::Config);
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{}\n{}", block.render(), help::HELP_SUFFIX);
        collect_block(records, &block);
        return ExitCode::from(1);
    }
    let resolved = match roots::resolve(args) {
        Ok(resolved) => resolved,
        Err(error) => return error.emit_recorded(stdout, stderr, records),
    };
    if let Err(error) = roots::check_icons(&resolved) {
        return error.emit_recorded(stdout, stderr, records);
    }
    if let Err(error) = roots::check_resource_bundles(args, &config.locales) {
        return error.emit_recorded(stdout, stderr, records);
    }
    // Write-failure probes are check-mode exceptions (no writes are
    // attempted, mirroring `mxmlc` check mode): skipped entirely
    // when checking, and under the typed in-memory sink (the
    // primary output never touches disk, so writability is moot).
    let output_raw = args.output.as_deref().unwrap_or_default();
    if !args.is_check_mode()
        && sink.is_none()
        && let Some(report) = output::bad_link_report(args)
    {
        output::emit_link_report_failure_recorded(output_raw, &report, stderr, records);
        return ExitCode::from(1);
    }
    if !args.is_check_mode() && sink.is_none() && output::output_tmp_unwritable(args) {
        output::emit_bad_output_recorded(args, stderr, records);
        return ExitCode::SUCCESS;
    }
    // Watch mode: iteration 1 runs the same roots → build tail as
    // the one-shot path below, then poll-and-rebuild.
    if args.is_watch_mode() {
        return watch::run_watch_loop(args, &config, stdout, stderr);
    }
    // Library compile/export (SWC directory or archive).
    match library::build_with_sink(
        args,
        &config,
        &resolved,
        library::BuildSeams {
            sink,
            progress,
            records,
        },
        stdout,
        stderr,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = write!(stderr, "{}", error.render());
            if let Some(collector) = records {
                collector.extend(error.records());
            }
            ExitCode::from(1)
        }
    }
}
