//! `flex-cli` library surface: the modern `flex` front end.
//!
//! `flex build` / `flex check` parse with clap here and translate to
//! the exact argv the `mxmlc` pipeline consumes ([`translate`]);
//! compilation, diagnostics and exit codes are then produced by
//! `mxmlc_cli::cli::run` itself — single-file truth, no second
//! implementation of the pipeline. See `docs/workflow/modern-cli.md`
//! for the flag mapping table and the slice-1 gaps.

pub mod args;
pub mod translate;

use std::process::ExitCode;

use clap::Parser as _;

use args::Cli;

/// Parse `raw` (argv without the program name) as a `flex`
/// invocation and translate it to the `mxmlc` argv.
///
/// # Errors
///
/// Returns the clap error unchanged when the modern surface itself
/// rejects the input (unknown subcommand/flag, bad value, `--help`,
/// `--version`); [`run`] renders those. Accepted inputs always
/// translate — validation beyond the modern surface (missing or
/// multiple targets, mixed `--target`/positional forms, config
/// errors) is the pipeline's own and keeps its diagnostics.
pub fn translate(raw: &[String]) -> Result<Vec<String>, clap::Error> {
    let parsed =
        Cli::try_parse_from(std::iter::once("flex".to_string()).chain(raw.iter().cloned()))?;
    Ok(translate::command_argv(&parsed.command))
}

/// Production entry point (mirror of `mxmlc_cli::cli::run`): parse
/// the modern surface, delegate to the shared pipeline.
pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let argv = match translate(raw) {
        Ok(argv) => argv,
        Err(error) => return render_clap_error(&error, stdout, stderr),
    };
    mxmlc_cli::cli::run(&argv, stdout, stderr)
}

/// Render a `flex`-surface clap error the clap way: help/version to
/// stdout with exit 0, everything else to stderr with exit 2.
fn render_clap_error(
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
