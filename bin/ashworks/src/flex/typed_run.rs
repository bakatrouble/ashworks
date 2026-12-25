//! Typed/facade compile runners shared by the `ashworks` run path
//! and the project layer: `compile_typed` results materialized
//! to disk, and the legacy argv facade kept for the front-end
//! modes and empty-path rejections the typed entry refuses
//! (see [`super`] module docs).

use std::process::ExitCode;

use super::diag_render::{ModernDiag, emit_stderr, write_simple_error};
use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use ash_compiler::{TargetKind, compile_argv};

/// Materialize typed-compile artifacts to disk (slice
/// 1 made `compile_typed` emission in-memory; this front end is
/// a CLI, so its outputs land on disk like the legacy bins —
/// parent directories created as the pipeline would). Check-only
/// results carry placeholder paths and write nothing. A failed
/// write reports in the pipeline's `cannot write` shape, exit 2.
fn materialize_artifacts(
    result: &ash_compiler::CompileResult,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
) -> ExitCode {
    let _ = write!(stdout, "{}", result.stdout);
    emit_stderr(&result.diagnostics, &result.stderr, diag, stderr);
    if result.check_only {
        return ExitCode::SUCCESS;
    }
    for artifact in &result.artifacts {
        let Some(path) = &artifact.path else {
            continue;
        };
        let written = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, &artifact.bytes));
        if let Err(error) = written {
            write_simple_error(
                stderr,
                diag,
                &format!("cannot write '{}': {error}", path.display()),
            );
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

/// Run application groups through the typed compile API,
/// re-emitting captured text verbatim with the numeric exit code.
/// The compile runs under the progress display (TTY-only;
/// see [`super::progress`]) — the ticker clears before the
/// captured streams re-emit, so they stay byte-identical.
pub(crate) fn run_typed_app(
    groups: MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
) -> ExitCode {
    let display = super::progress::ProgressDisplay::new();
    let mut request = ash_compiler::CompileRequest::application(groups);
    request.progress = display.sink();
    match display.run(|| ash_compiler::compile_typed(&request)) {
        Ok(result) => materialize_artifacts(&result, stdout, stderr, diag),
        Err(diagnostics) => {
            let _ = write!(stdout, "{}", diagnostics.stdout());
            emit_stderr(diagnostics.records(), diagnostics.stderr(), diag, stderr);
            ExitCode::from(diagnostics.exit_code())
        }
    }
}

/// Run library groups through the typed compile API (see
/// [`run_typed_app`]).
pub(crate) fn run_typed_lib(
    args: CompcInvocation,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
) -> ExitCode {
    let display = super::progress::ProgressDisplay::new();
    let mut request = ash_compiler::CompileRequest::library(args);
    request.progress = display.sink();
    match display.run(|| ash_compiler::compile_typed(&request)) {
        Ok(result) => materialize_artifacts(&result, stdout, stderr, diag),
        Err(diagnostics) => {
            let _ = write!(stdout, "{}", diagnostics.stdout());
            emit_stderr(diagnostics.records(), diagnostics.stderr(), diag, stderr);
            ExitCode::from(diagnostics.exit_code())
        }
    }
}

/// Delegate one application pipeline argv to the `mxmlc`
/// pipeline (the legacy fallback for front-end modes and
/// empty-PathBuf rejections): run it with in-memory writers, then
/// re-emit the captured stdout/stderr verbatim and return its
/// exit code, so bytes and codes are exactly the direct
/// pipeline's. `ashworks` has no watch surface, so one-shot capture
/// is safe here (watch stays on the direct entries in the
/// pipeline binaries).
pub(crate) fn run_facade_app(
    argv: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
) -> ExitCode {
    match compile_argv(argv, TargetKind::Application) {
        Ok(output) => {
            let _ = write!(stdout, "{}", output.stdout);
            emit_stderr(&output.diagnostics, &output.stderr, diag, stderr);
            ExitCode::SUCCESS
        }
        Err(diagnostics) => {
            let _ = write!(stdout, "{}", diagnostics.stdout());
            emit_stderr(diagnostics.records(), diagnostics.stderr(), diag, stderr);
            ExitCode::from(diagnostics.exit_code())
        }
    }
}

/// Render a `ashworks`-surface clap error the clap way: help/version to
/// stdout with exit 0, everything else to stderr with exit 2.
pub(crate) fn render_clap_error(
    error: &clap::Error,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let text = error.render().to_string();
    if error.use_stderr() {
        let _ = write!(stderr, "{text}");
    } else {
        let _ = write!(stdout, "{text}");
    }
    let code = u8::try_from(error.exit_code()).unwrap_or(2);
    ExitCode::from(code)
}
