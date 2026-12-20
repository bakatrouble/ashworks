//! `ashworks fmt` / `ashworks lint` delegation: the
//! clap subcommands in [`super::args`] translate to the
//! argv-free library runners (`flex_format::format_run` /
//! `flex_lint::lint_run`) with the former standalone
//! `asformat`/`aslint` flag surface unchanged, so help
//! text, config layering, per-file output ordering and
//! exit codes are single-sourced in the libraries. The
//! standalone binaries are gone; these subcommands are
//! the only front ends.
//!
//! The runners take `std::io::Write` writers; `flex::run`
//! takes `fmt::Write` writers (the pipeline facade shape),
//! so [`super::kit_bridge::FmtWriter`] bridges them. Stdin mode (`-`) reads the process stdin on the
//! production path; [`run_fmt_with_stdin_in_dir`] /
//! [`run_lint_with_stdin_in_dir`] are the injected-stdin /
//! config-dir seams the test tree drives (the former
//! standalone adapters' `run_with_stdin[_in_dir]` shape).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args as ClapArgs;

use super::kit_bridge::FmtWriter;

/// `ashworks fmt` arguments: the former `asformat` flag
/// surface verbatim, translated to
/// `flex_format::format_run::FormatRunParams` by
/// [`run_fmt`]. Compilation is never involved; the
/// project layer never applies. (Defined here since
/// freed `args.rs`'s line budget for the tool subcommands;
/// `args::FmtArgs` re-exports this type.)
#[derive(Debug, ClapArgs)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per asformat flag; the struct mirrors the standalone CLI surface"
)]
pub struct FmtArgs {
    /// Write formatted output back to each file.
    #[arg(short = 'w', long)]
    pub write_files: bool,
    /// List files whose formatting differs from the input.
    #[arg(short = 'l', long)]
    pub list_files: bool,
    /// Exit non-zero if any file would change; write nothing.
    #[arg(long)]
    pub check: bool,
    /// Indent with spaces instead of tabs.
    #[arg(long)]
    pub use_spaces: bool,
    /// Spaces per indent level (with `--use-spaces`).
    #[arg(long)]
    pub tab_size: Option<usize>,
    /// Maximum blank lines preserved between lines.
    #[arg(long)]
    pub max_blank_lines: Option<usize>,
    /// Do not end the output with a final newline.
    #[arg(long)]
    pub no_final_newline: bool,
    /// Statement semicolons: insert (Royale default), ignore
    /// (preserve as authored), or remove.
    #[arg(long, value_parser = ["insert", "ignore", "remove"])]
    pub semicolons: Option<String>,
    /// Load a formatter configuration file (repeatable; later
    /// files win for the same option).
    #[arg(long = "load-config", value_name = "PATH")]
    pub load_config: Vec<PathBuf>,
    /// Do not load a local `asformat-config.xml` from the
    /// working directory (explicit `--load-config` files
    /// still load).
    #[arg(long = "skip-local-config-file")]
    pub skip_local_config_file: bool,
    /// Worker threads for per-file formatting (0 or omitted:
    /// available parallelism capped at 16; 1: sequential).
    /// Per-file output is replayed in argument order, so
    /// results are identical for every value.
    #[arg(long, value_name = "N")]
    pub threads: Option<usize>,
    /// `.as`/`.mxml` files or directories (searched recursively),
    /// or `-` for standard input (XML sniffed by leading `<`).
    #[arg(required = true, value_name = "PATH")]
    pub paths: Vec<PathBuf>,
}

/// `ashworks lint` arguments: the former `aslint` flag
/// surface verbatim, translated
/// to `flex_lint::lint_run::LintRunParams` by [`run_lint`].
/// Compilation is never involved; the project layer never
/// applies. (Defined here since; `args::LintArgs`
/// re-exports this type.)
#[derive(Debug, ClapArgs)]
pub struct LintArgs {
    /// Enable a rule (comma-separated allowed; repeatable).
    /// All eight default rules are already on.
    #[arg(long, value_name = "RULE")]
    pub enable: Vec<String>,
    /// Disable a rule (comma-separated allowed; repeatable).
    /// Disables win over enables.
    #[arg(long, value_name = "RULE")]
    pub disable: Vec<String>,
    /// List rules with their effective state, then exit.
    #[arg(long)]
    pub list_rules: bool,
    /// Load a configuration file (repeatable; later files win
    /// for the same rule; relative to the working directory).
    #[arg(long = "load-config", value_name = "PATH")]
    pub load_config: Vec<PathBuf>,
    /// Skip a local `aslint-config.xml` (explicit files still load).
    #[arg(long = "skip-local-config-file")]
    pub skip_local_config_file: bool,
    /// Ignore parsing problems (bare = true; or `=true`/`=false`).
    #[arg(
        long = "ignore-parsing-problems",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub ignore_parsing_problems: Option<bool>,
    /// Worker threads for per-file linting (0 or omitted:
    /// available parallelism capped at 16; 1: sequential).
    /// Diagnostics are replayed in argument order, so
    /// results are identical for every value.
    #[arg(long, value_name = "N")]
    pub threads: Option<usize>,
    /// `.as`/`.mxml` files or directories (recursive), or `-` (stdin, AS).
    #[arg(value_name = "PATH")]
    pub paths: Vec<PathBuf>,

    /// Replace stdout with a JSON document (the captured
    /// diagnostic lines as strings; stderr forwards verbatim).
    #[arg(long)]
    pub json: bool,
}

/// `ashworks fmt` arguments to library parameters (the
/// former standalone adapter's conversion, verbatim).
fn fmt_params(args: &FmtArgs) -> flex_format::format_run::FormatRunParams {
    flex_format::format_run::FormatRunParams {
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
    }
}

/// Run `ashworks fmt` with an injected stdin and local-config
/// discovery directory (the former `asformat` adapter's
/// seams; production goes through [`run_fmt`]).
pub fn run_fmt_with_stdin_in_dir(
    args: &FmtArgs,
    stdin: &mut dyn std::io::Read,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
    config_dir: &Path,
) -> ExitCode {
    let params = fmt_params(args);
    flex_format::format_run::run_with_stdin_in_dir(&params, stdin, stdout, stderr, config_dir)
}

/// Run `ashworks fmt`: delegate to the `flex-format` library
/// runner with the former `asformat` options, the process
/// stdin, and local discovery in the working directory.
pub(crate) fn run_fmt(
    args: &FmtArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let mut stdin = std::io::stdin();
    let code = {
        let mut out = FmtWriter::new(stdout);
        let mut err = FmtWriter::new(stderr);
        let code = run_fmt_with_stdin_in_dir(args, &mut stdin, &mut out, &mut err, Path::new("."));
        let _ = out.flush();
        let _ = err.flush();
        code
    };
    super::kit_bridge::report_ids_stats(stderr);
    code
}

/// Run `ashworks lint` with an injected stdin and
/// local-config discovery directory (the former `aslint`
/// adapter's seams; the `--json` capture mode is not part
/// of this seam). Production goes through [`run_lint`].
pub fn run_lint_with_stdin_in_dir(
    args: &LintArgs,
    stdin: &mut dyn std::io::Read,
    stdout: &mut dyn std::io::Write,
    stderr: &mut dyn std::io::Write,
    config_dir: &Path,
) -> ExitCode {
    let params = lint_params(args);
    flex_lint::lint_run::run_with_stdin_in_dir(&params, stdin, stdout, stderr, config_dir)
}

/// Run `ashworks lint`: delegate to the `flex-lint` library
/// runner with the former `aslint` options. `--json`
/// captures the runner's stdout as diagnostic lines into one
/// JSON document (stderr forwards verbatim).
pub(crate) fn run_lint(
    args: &LintArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let code = if args.json {
        run_lint_json(args, stdout, stderr)
    } else {
        let mut stdin = std::io::stdin();
        let mut out = FmtWriter::new(stdout);
        let mut err = FmtWriter::new(stderr);
        let code = run_lint_with_stdin_in_dir(args, &mut stdin, &mut out, &mut err, Path::new("."));
        let _ = out.flush();
        let _ = err.flush();
        code
    };
    super::kit_bridge::report_ids_stats(stderr);
    code
}

fn lint_params(args: &LintArgs) -> flex_lint::lint_run::LintRunParams {
    flex_lint::lint_run::LintRunParams {
        enable: args.enable.clone(),
        disable: args.disable.clone(),
        list_rules: args.list_rules,
        load_config: args.load_config.clone(),
        skip_local_config_file: args.skip_local_config_file,
        ignore_parsing_problems: args.ignore_parsing_problems,
        threads: args.threads,
        paths: args.paths.clone(),
    }
}

/// `ashworks lint --json`: capture the runner's streams, forward
/// stderr verbatim, and emit one JSON document whose
/// `diagnostics` are the captured stdout lines.
fn run_lint_json(
    args: &LintArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let params = lint_params(args);
    let mut captured_out = String::new();
    let mut captured_err = String::new();
    let (code, code_n) = {
        let mut out = FmtWriter::new(&mut captured_out);
        let mut err = FmtWriter::new(&mut captured_err);
        let code = flex_lint::lint_run::run(&params, &mut out, &mut err);
        let _ = out.flush();
        let _ = err.flush();
        // `ExitCode` has no stable numeric accessor: probe.
        let code_n = (0u16..=255)
            .find(|&n| code == ExitCode::from(u8::try_from(n).unwrap_or(u8::MAX)))
            .map_or(1, |n| u8::try_from(n).unwrap_or(1));
        (code, code_n)
    };
    let _ = write!(stderr, "{captured_err}");
    super::kit_bridge::write_json_stdout(
        stdout,
        &serde_json::json!({
            "tool": "lint",
            "success": code_n == 0,
            "exit_code": code_n,
            "diagnostics": captured_out.lines().map(str::to_string).collect::<Vec<_>>(),
        }),
    );
    code
}
