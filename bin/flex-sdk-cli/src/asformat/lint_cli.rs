//! `aslint` command line: read-only linting of `.as` files with
//! Royale's default-enabled ruleset, `--enable`/`--disable` rule
//! selection, `--list-rules`, and `aslint-config.xml` loading
//! (slice 4: `--load-config`, local discovery in the working
//! directory, `--skip-local-config-file`).
//!
//! The binary is a separate entry point from `asformat`, mirroring
//! Royale's split (`asformat` formatter, `aslint` linter): linting
//! never writes, and a second binary keeps the formatter's flag
//! surface and exit codes untouched.
//!
//! Exit codes: 0 = clean; 1 = lint findings (no parse failures);
//! 2 = a parse failure was reported (including per-block MXML
//! script parse errors; unless `--ignore-parsing-problems` is
//! in effect, slice 5 — then an unparseable file produces no
//! diagnostic and cannot force exit 2), or a fatal error
//! (missing file, unknown rule, CLI misuse, or fatal config —
//! Royale exits 4; see the doc). Diagnostics go to
//! stdout, one per line as `path:line:column: rule: message`,
//! in file input order then position order; fatal errors go to
//! stderr. See `docs/workflow/formatter-linter.md`.

use crate::asformat::lint::{Diagnostic, LintOptions, RuleId, lint_source};
use crate::asformat::lint_config::{ConfigError, load_layered};
use crate::asformat::lint_mxml::lint_mxml_source_named;
use crate::asformat::par_files::{
    CapturedOutput, collect, indexed_parallel, resolve_threads, serial_buffered,
};
use clap::Parser;
use std::collections::BTreeSet;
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
    run_cli(&cli, config_dir, stdin, stdout, stderr)
}

/// Run with the process's real stdin.
pub fn run(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let mut stdin = std::io::stdin();
    run_with_stdin(args, &mut stdin, stdout, stderr)
}

/// Build the effective options (exit 2 on the first problem).
///
/// Precedence, lowest to highest (Royale's `Configurator`
/// order): defaults, explicit `--load-config` files in argument
/// order (a later file replaces an earlier file's value for the
/// same rule), the local `aslint-config.xml` in `config_dir`,
/// then the command line (enables applied, then disables win,
/// as before). CLI rule names are validated first, so an
/// unknown `--enable`/`--disable` name is reported before any
/// configuration problem, as Royale's first CLI parse would.
fn build_options(
    cli: &Cli,
    config_dir: &Path,
    stderr: &mut dyn Write,
) -> Result<(LintOptions, Vec<PathBuf>), ExitCode> {
    let enable = crate::asformat::lint_opts::parse_rule_specs(&cli.enable).map_err(|name| {
        unknown_rule(&name, stderr);
        ExitCode::from(2)
    })?;
    let disable: BTreeSet<RuleId> = crate::asformat::lint_opts::parse_rule_specs(&cli.disable)
        .map_err(|name| {
            unknown_rule(&name, stderr);
            ExitCode::from(2)
        })?
        .into_iter()
        .map(|(rule, _)| rule)
        .collect();
    // Defaults (the 8-rule library default) < explicit files <
    // local file (see `load_layered` in `lint_config`); the
    // command line applies on top below.
    let layered =
        load_layered(&cli.load_config, config_dir, cli.skip_local_config_file).map_err(|e| {
            config_problem(&e, stderr);
            ExitCode::from(2)
        })?;
    let mut opts = layered.opts;
    for (rule, value) in enable {
        match value {
            Some(crate::asformat::lint_opts::RuleSpecValue::Amount(threshold)) => {
                opts.set_int_rule(rule, Some(threshold));
            }
            Some(crate::asformat::lint_opts::RuleSpecValue::Position(position)) => {
                opts.set_enum_rule(rule, Some(position));
            }
            None => {
                if let Some(default) = LintOptions::default_int_value(rule) {
                    if opts.int_value(rule).is_none() {
                        opts.set_int_rule(rule, Some(default));
                    } else {
                        opts.enabled.insert(rule);
                    }
                } else if let Some(default) = LintOptions::default_enum_value(rule) {
                    if opts.enum_value(rule).is_none() {
                        opts.set_enum_rule(rule, Some(default));
                    } else {
                        opts.enabled.insert(rule);
                    }
                } else {
                    opts.enabled.insert(rule);
                }
            }
        }
    }
    for rule in &disable {
        opts.set_int_rule(*rule, None);
        opts.set_enum_rule(*rule, None);
        opts.enabled.remove(rule);
    }
    if let Some(ignore) = cli.ignore_parsing_problems {
        opts.ignore_parsing_problems = ignore;
    }
    // `<files>` feeds the same variable CLI positionals fill:
    // a non-empty CLI list replaces the config list entirely
    // (Royale's cross-source `storeValue` clear on re-parse).
    let files = if cli.paths.is_empty() {
        layered.files
    } else {
        cli.paths.clone()
    };
    Ok((opts, files))
}

fn config_problem(err: &ConfigError, stderr: &mut dyn Write) {
    let _ = writeln!(stderr, "aslint: {err}");
}

fn unknown_rule(name: &str, stderr: &mut dyn Write) {
    let valid: Vec<&str> = RuleId::ALL.iter().map(|rule| rule.name()).collect();
    let _ = writeln!(
        stderr,
        "aslint: unknown rule '{name}' (valid rules: {})",
        valid.join(", ")
    );
}

/// Parse comma-separated rule names from every flag value; the
/// first unknown name is the error. Empty segments (trailing
/// commas) are ignored.
fn run_cli(
    cli: &Cli,
    config_dir: &Path,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let (opts, paths) = match build_options(cli, config_dir, stderr) {
        Ok(built) => built,
        Err(code) => return code,
    };
    if cli.list_rules {
        for rule in RuleId::ALL {
            let state = if opts.is_enabled(rule) {
                "enabled"
            } else {
                "disabled"
            };
            let _ = writeln!(stdout, "{}: {state}", rule.name());
        }
        return ExitCode::from(0);
    }
    if paths.is_empty() {
        let _ = writeln!(
            stderr,
            "aslint: at least one PATH is required (or pass --list-rules)"
        );
        return ExitCode::from(2);
    }
    // Standard input is a single-file mode (CLI `-` only; a
    // config entry resolving to `<dir>/...` never matches).
    if paths.len() == 1 && paths[0].as_os_str() == "-" {
        return run_stdin_mode(&opts, stdin, stdout, stderr);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut had_error = false;
    for path in &paths {
        if let Err(message) = collect(path, "are linted", &mut files) {
            let _ = writeln!(stderr, "aslint: {message}");
            had_error = true;
        }
    }
    if had_error {
        return ExitCode::from(2);
    }
    let mut findings = false;
    let mut fatal = false;
    let threads = resolve_threads(cli.threads);
    if let Some(captured) = indexed_parallel(&files, threads, |path| capture_file(&opts, path)) {
        // Parallel capture done; replay diagnostics in
        // argv order.
        for captured in captured {
            let outcome = captured.replay(stdout, stderr);
            findings |= outcome.findings;
            fatal |= outcome.fatal;
        }
    } else {
        // FLEX-253: interleaved loop on the resolved pool.
        let (out_buf, err_buf, found, fat) = serial_buffered(&files, threads, |path, out, err| {
            let outcome = capture_file(&opts, path).replay(out, err);
            (outcome.findings, outcome.fatal)
        });
        let _ = stdout.write_all(&out_buf);
        let _ = stderr.write_all(&err_buf);
        findings |= found;
        fatal |= fat;
    }
    exit_code(findings, fatal)
}

/// 0 clean, 1 findings, 2 parse failure or fatal error.
fn exit_code(findings: bool, fatal: bool) -> ExitCode {
    if fatal {
        ExitCode::from(2)
    } else if findings {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}

fn run_stdin_mode(
    opts: &LintOptions,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let mut src = String::new();
    if let Err(err) = stdin.read_to_string(&mut src) {
        let _ = writeln!(stderr, "aslint: reading stdin: {err}");
        return ExitCode::from(2);
    }
    report("<stdin>", &lint_source(&src, opts), stdout)
}

/// What happened with one file.
struct FileOutcome {
    findings: bool,
    /// Parse failure or I/O error (exit 2, continues with other
    /// files).
    fatal: bool,
}

/// One file's captured lint result: its stdout/stderr
/// bytes plus outcome flags, replayed in argv order (see
/// `par_files`).
struct CapturedLint {
    output: CapturedOutput,
    findings: bool,
    fatal: bool,
}

impl CapturedLint {
    fn replay(self, stdout: &mut dyn Write, stderr: &mut dyn Write) -> FileOutcome {
        self.output.replay(stdout, stderr);
        FileOutcome {
            findings: self.findings,
            fatal: self.fatal,
        }
    }
}

/// Read and lint one file, capturing everything the serial
/// loop would have emitted.
fn capture_file(opts: &LintOptions, path: &Path) -> CapturedLint {
    let mut output = CapturedOutput::default();
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(err) => {
            let _ = writeln!(output.stderr, "{}: {err}", path.display());
            return CapturedLint {
                output,
                findings: false,
                fatal: true,
            };
        }
    };
    let result = if path.extension().is_some_and(|ext| ext == "mxml") {
        lint_mxml_source_named(&src, opts, path.file_name().and_then(|name| name.to_str()))
    } else {
        lint_source(&src, opts)
    };
    let outcome = report_outcome(&path.display().to_string(), &result, &mut output.stdout);
    CapturedLint {
        output,
        findings: outcome.findings,
        fatal: outcome.fatal,
    }
}

fn report(
    label: &str,
    result: &Result<Vec<Diagnostic>, crate::asformat::lint::ParseFailure>,
    stdout: &mut dyn Write,
) -> ExitCode {
    let outcome = report_outcome(label, result, stdout);
    exit_code(outcome.findings, outcome.fatal)
}

fn report_outcome(
    label: &str,
    result: &Result<Vec<Diagnostic>, crate::asformat::lint::ParseFailure>,
    stdout: &mut dyn Write,
) -> FileOutcome {
    match result {
        Ok(diags) => {
            // A parse-error diagnostic (rule `None`, only
            // produced per-block by MXML script linting) is
            // fatal like a whole-file parse failure: exit 2.
            let fatal = diags.iter().any(|diag| diag.rule.is_none());
            for diag in diags {
                let _ = writeln!(stdout, "{}", diag.render(label));
            }
            FileOutcome {
                findings: !diags.is_empty(),
                fatal,
            }
        }
        Err(failure) => {
            let _ = writeln!(stdout, "{}", failure.diagnostic().render(label));
            FileOutcome {
                findings: false,
                fatal: true,
            }
        }
    }
}
