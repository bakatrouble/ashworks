//! `flex fmt` / `flex lint` delegation (FLEX-301): the
//! clap subcommands in [`super::args`] translate to the
//! argv-free library runners (`flex_format::format_run` /
//! `flex_lint::lint_run`) with the standalone
//! `asformat`/`aslint` flag surface unchanged, so help
//! text, config layering, per-file output ordering and
//! exit codes are single-sourced in the libraries (the
//! standalone binaries in `bin/flex-fmt-cli` delegate to
//! the same runners).
//!
//! The runners take `std::io::Write` writers; `flex::run`
//! takes `fmt::Write` writers (the pipeline facade shape),
//! so [`FmtWriter`] bridges them (bytes buffer until
//! `flush`, UTF-8 sequences are never split across writes,
//! any remainder flushes on drop — the same adapter the
//! pre-extraction `flex-sdk-cli` dispatch used for these
//! tools). Stdin mode (`-`) reads the process stdin inside
//! the library runners, exactly as the standalone binaries
//! do; `flex::run` has no injected-stdin surface (matching
//! its compile delegation).

use std::io::Write as _;
use std::process::ExitCode;

use super::args::{FmtArgs, LintArgs};

/// Adapter letting an `io::Write`-taking library runner
/// write through the `fmt::Write` streams `flex::run` owns.
struct FmtWriter<'a> {
    inner: &'a mut dyn std::fmt::Write,
    buf: Vec<u8>,
}

impl FmtWriter<'_> {
    fn emit(&mut self) -> std::io::Result<()> {
        let text = String::from_utf8_lossy(&self.buf).into_owned();
        self.buf.clear();
        self.inner
            .write_str(&text)
            .map_err(|_| std::io::Error::other("fmt::Write failed"))
    }
}

impl std::io::Write for FmtWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.emit()
    }
}

impl Drop for FmtWriter<'_> {
    fn drop(&mut self) {
        let _ = self.emit();
    }
}

/// Run `flex fmt`: delegate to the `flex-format` library
/// runner with the standalone `asformat` options.
pub(crate) fn run_fmt(
    args: &FmtArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let params = flex_format::format_run::FormatRunParams {
        write_files: args.write_files,
        list_files: args.list_files,
        check: args.check,
        use_spaces: args.use_spaces,
        tab_size: args.tab_size,
        max_blank_lines: args.max_blank_lines,
        no_final_newline: args.no_final_newline,
        semicolons: args.semicolons.clone(),
        load_config: args.load_config.clone(),
        skip_local_config_file: args.skip_local_config_file,
        threads: args.threads,
        paths: args.paths.clone(),
    };
    let mut out = FmtWriter {
        inner: &mut *stdout,
        buf: Vec::new(),
    };
    let mut err = FmtWriter {
        inner: &mut *stderr,
        buf: Vec::new(),
    };
    let code = flex_format::format_run::run(&params, &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();
    code
}

/// Run `flex lint`: delegate to the `flex-lint` library
/// runner with the standalone `aslint` options.
pub(crate) fn run_lint(
    args: &LintArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let params = flex_lint::lint_run::LintRunParams {
        enable: args.enable.clone(),
        disable: args.disable.clone(),
        list_rules: args.list_rules,
        load_config: args.load_config.clone(),
        skip_local_config_file: args.skip_local_config_file,
        ignore_parsing_problems: args.ignore_parsing_problems,
        threads: args.threads,
        paths: args.paths.clone(),
    };
    let mut out = FmtWriter {
        inner: &mut *stdout,
        buf: Vec::new(),
    };
    let mut err = FmtWriter {
        inner: &mut *stderr,
        buf: Vec::new(),
    };
    let code = flex_lint::lint_run::run(&params, &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();
    code
}
