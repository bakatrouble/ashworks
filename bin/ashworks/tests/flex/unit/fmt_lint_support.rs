//! Glue for the moved `asformat`/`aslint` adapter tests:
//! the former standalone binaries' `run_with_stdin[_in_dir]`
//! entry shapes, re-implemented over the top-level
//! `ashworks fmt`/`ashworks lint` clap parse plus the
//! [`ashworks::flex::fmt_lint`] injected-stdin seams. Clap
//! errors render exactly as the former adapters did
//! (`err.print()`, exit 2 on stderr / 0 otherwise).

use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use ashworks::flex::args::{Cli, Command};
use ashworks::flex::fmt_lint::run_fmt_with_stdin_in_dir;
use ashworks::flex::fmt_lint::run_lint_with_stdin_in_dir as fmt_lint_run_lint_with_stdin_in_dir;
use ashworks::flex::fmt_lint::{FmtArgs, LintArgs};
use clap::Parser as _;

fn parse_fmt(args: &[String]) -> Result<FmtArgs, ExitCode> {
    let invocation: Vec<String> = std::iter::once("ashworks".to_string())
        .chain(["fmt".to_string()])
        .chain(args.iter().cloned())
        .collect();
    match Cli::try_parse_from(invocation) {
        Ok(cli) => match cli.command {
            Command::Fmt(args) => Ok(args),
            _ => unreachable!("first token is fmt"),
        },
        Err(error) => Err(render_clap_error(&error)),
    }
}

fn parse_lint(args: &[String]) -> Result<LintArgs, ExitCode> {
    let invocation: Vec<String> = std::iter::once("ashworks".to_string())
        .chain(["lint".to_string()])
        .chain(args.iter().cloned())
        .collect();
    match Cli::try_parse_from(invocation) {
        Ok(cli) => match cli.command {
            Command::Lint(args) => Ok(args),
            _ => unreachable!("first token is lint"),
        },
        Err(error) => Err(render_clap_error(&error)),
    }
}

fn render_clap_error(error: &clap::Error) -> ExitCode {
    let code = if error.use_stderr() { 2 } else { 0 };
    let _ = error.print();
    ExitCode::from(code)
}

/// Former `flex_fmt_cli::cli::run_with_stdin`.
pub(crate) fn run_format_with_stdin(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    run_format_with_stdin_in_dir(args, stdin, stdout, stderr, Path::new("."))
}

/// Former `flex_fmt_cli::cli::run_with_stdin_in_dir`.
pub(crate) fn run_format_with_stdin_in_dir(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    config_dir: &Path,
) -> ExitCode {
    let fmt_args = match parse_fmt(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    run_fmt_with_stdin_in_dir(&fmt_args, stdin, stdout, stderr, config_dir)
}

/// Former `flex_fmt_cli::lint_cli::run_with_stdin`.
pub(crate) fn run_lint_with_stdin(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    run_lint_with_stdin_in_dir(args, stdin, stdout, stderr, Path::new("."))
}

/// Former `flex_fmt_cli::lint_cli::run_with_stdin_in_dir`
/// (the modern `--json` capture mode is not part of this
/// seam, mirroring the former adapter which had no such
/// flag).
pub(crate) fn run_lint_with_stdin_in_dir(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    config_dir: &Path,
) -> ExitCode {
    let lint_args = match parse_lint(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    fmt_lint_run_lint_with_stdin_in_dir(&lint_args, stdin, stdout, stderr, config_dir)
}
