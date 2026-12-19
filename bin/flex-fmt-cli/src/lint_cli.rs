//! `aslint` command-line adapter: the clap argv surface
//! (spellings, help text, exit codes) for read-only linting
//! of `.as`/`.mxml` files, delegating to the argv-free
//! runner in `flex_lint::lint_run` (FLEX-301). All
//! behaviour — rule selection, layered config loading,
//! per-file capture/replay, the 0/1/2 exit-code contract —
//! lives in the library; this module only parses argv into
//! `flex_lint::lint_run::LintRunParams` and renders clap
//! errors exactly as the pre-extraction binary did.

use clap::Parser;
use flex_lint::lint_run::LintRunParams;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Lint ActionScript 3/MXML source files (Royale's
/// default-enabled ruleset; see `docs/workflow/formatter-linter.md`).
#[derive(Debug, Parser)]
#[command(name = "aslint", version, about)]
struct Cli {
    /// Enable a rule (comma-separated allowed; repeatable).
    /// All eight default rules are already on.
    #[arg(long, value_name = "RULE")]
    enable: Vec<String>,
    /// Disable a rule (comma-separated allowed; repeatable).
    /// Disables win over enables.
    #[arg(long, value_name = "RULE")]
    disable: Vec<String>,
    /// List rules with their effective state, then exit.
    #[arg(long)]
    list_rules: bool,
    /// Load a configuration file (repeatable; later files win
    /// for the same rule; relative to the working directory).
    #[arg(long = "load-config", value_name = "PATH")]
    load_config: Vec<PathBuf>,
    /// Skip a local `aslint-config.xml` (explicit files still load).
    #[arg(long = "skip-local-config-file")]
    skip_local_config_file: bool,
    /// Ignore parsing problems (bare = true; or `=true`/`=false`).
    #[arg(
        long = "ignore-parsing-problems",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    ignore_parsing_problems: Option<bool>,
    /// Worker threads for per-file linting (0 or omitted:
    /// available parallelism capped at 16; 1: sequential).
    /// Diagnostics are replayed in argument order, so
    /// results are identical for every value.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// `.as`/`.mxml` files or directories (recursive), or `-` (stdin, AS).
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
}

impl From<&Cli> for LintRunParams {
    fn from(cli: &Cli) -> Self {
        Self {
            enable: cli.enable.clone(),
            disable: cli.disable.clone(),
            list_rules: cli.list_rules,
            load_config: cli.load_config.clone(),
            skip_local_config_file: cli.skip_local_config_file,
            ignore_parsing_problems: cli.ignore_parsing_problems,
            threads: cli.threads,
            paths: cli.paths.clone(),
        }
    }
}

/// Run with injected stdin; local discovery uses the cwd.
pub fn run_with_stdin(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    run_with_stdin_in_dir(args, stdin, stdout, stderr, Path::new("."))
}

/// [`run_with_stdin`] with an explicit local-discovery dir.
pub fn run_with_stdin_in_dir(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    config_dir: &Path,
) -> ExitCode {
    let cli =
        match Cli::try_parse_from(std::iter::once("aslint").chain(args.iter().map(String::as_str)))
        {
            Ok(cli) => cli,
            Err(err) => {
                let code = if err.use_stderr() { 2 } else { 0 };
                let _ = err.print();
                return ExitCode::from(code);
            }
        };
    let params = LintRunParams::from(&cli);
    flex_lint::lint_run::run_with_stdin_in_dir(&params, stdin, stdout, stderr, config_dir)
}

/// Run with the process's real stdin.
pub fn run(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let mut stdin = std::io::stdin();
    let code = run_with_stdin(args, &mut stdin, &mut *stdout, &mut *stderr);
    crate::report_ids_stats(stderr);
    code
}
