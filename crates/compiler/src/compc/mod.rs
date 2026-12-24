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
pub mod help;
pub(crate) mod jobs_flag;
pub mod library;
pub mod order;
pub mod output;
pub mod roots;
pub(crate) mod watch;

use std::process::ExitCode;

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
    let args = match args::CompcInvocation::parse(raw) {
        Ok(args) => args,
        Err(error) => {
            let _ = write!(stdout, "{}", help::start_message());
            let _ = write!(stderr, "{}", error.line);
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
    ash_driver::structdiag::run_structured(
        format,
        "compc",
        env!("CARGO_PKG_VERSION"),
        args.diagnostics_output.as_deref().map(std::path::Path::new),
        stdout,
        stderr,
        |out, err| run_parsed(&args, None, None, out, err),
    )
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
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let format =
        ash_driver::structdiag::DiagnosticsFormat::from_flag(args.diagnostics_format.as_deref());
    ash_driver::structdiag::run_structured(
        format,
        "compc",
        env!("CARGO_PKG_VERSION"),
        args.diagnostics_output.as_deref().map(std::path::Path::new),
        stdout,
        stderr,
        |out, err| run_parsed(args, sink, progress, out, err),
    )
}

/// Post-parse body, split out of [`run`] so structured mode can wrap
/// `stderr` once.
fn run_parsed(
    args: &args::CompcInvocation,
    sink: Option<&crate::compile_api::ArtifactSink>,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Watch composition is a usage error: reject before any config
    // load or compile, exactly like other command-line errors.
    if args.is_watch_mode()
        && let Err(code) = watch::validate_watch_composition(args, stdout, stderr)
    {
        return code;
    }
    let tokens = config::token_context(args);
    let Ok(config) = config::resolve(args, &tokens, stdout, stderr) else {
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
        let _ = write!(stdout, "{}", help::start_message());
        let _ = writeln!(stderr, "command line: Error: {body}");
        let _ = write!(stderr, "{}", help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    // `output` is a required configuration variable for compc.
    if args.output.is_none() {
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(
            stderr,
            "Error: configuration variable 'output' was not set\n{}",
            help::HELP_SUFFIX
        );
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
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(
            stderr,
            "Error: nothing was specified to be included in the library\n{}",
            help::HELP_SUFFIX
        );
        return ExitCode::from(1);
    }
    let resolved = match roots::resolve(args) {
        Ok(resolved) => resolved,
        Err(error) => return error.emit(stdout, stderr),
    };
    if let Err(error) = roots::check_icons(&resolved) {
        return error.emit(stdout, stderr);
    }
    if let Err(error) = roots::check_resource_bundles(args, &config.locales) {
        return error.emit(stdout, stderr);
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
        output::emit_link_report_failure(output_raw, &report, stderr);
        return ExitCode::from(1);
    }
    if !args.is_check_mode() && sink.is_none() && output::output_tmp_unwritable(args) {
        output::emit_bad_output(args, stderr);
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
        library::BuildSeams { sink, progress },
        stdout,
        stderr,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        // `\u{1}`-marked messages are preformatted compiler
        // error text (bundle directive validation), written
        // verbatim instead of the generic `Error:` framing.
        Err(message) => {
            if let Some(raw) = message.strip_prefix('\u{1}') {
                let _ = write!(stderr, "{raw}");
            } else {
                let _ = writeln!(stderr, "Error: {message}");
            }
            ExitCode::from(1)
        }
    }
}
