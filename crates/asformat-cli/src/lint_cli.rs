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
//! 2 = a parse failure was reported (unless
//! `--ignore-parsing-problems` is in effect, slice 5 — then an
//! unparseable file produces no diagnostic and cannot force
//! exit 2), or a fatal error (missing or unsupported file,
//! unknown rule name, CLI misuse, or a fatal configuration
//! problem — Royale exits 4 for those; see the doc). Diagnostics
//! (including parse failures) go to stdout, one per line as
//! `path:line:column: rule: message`, in file input order then
//! position order; fatal errors go to stderr. See
//! `docs/workflow/formatter-linter.md` for the full contract.

use crate::lint::{Diagnostic, LintOptions, RuleId, lint_source};
use crate::lint_config::{ConfigError, apply_config, load_config_file};
use clap::Parser;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Lint ActionScript 3 source files (FLEX-21 slice 2: Royale's
/// default-enabled ruleset; `.as` only — see
/// `docs/workflow/formatter-linter.md`).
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
    /// Load a config file (repeatable; later files win per rule).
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
    /// `.as` files or directories (searched recursively), or `-`
    /// for standard input.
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
) -> Result<LintOptions, ExitCode> {
    let enable = parse_rule_names(&cli.enable).map_err(|name| {
        unknown_rule(&name, stderr);
        ExitCode::from(2)
    })?;
    let disable: BTreeSet<RuleId> = parse_rule_names(&cli.disable)
        .map_err(|name| {
            unknown_rule(&name, stderr);
            ExitCode::from(2)
        })?
        .into_iter()
        .collect();
    let mut enabled: BTreeSet<RuleId> = RuleId::ALL.into_iter().collect();
    // Explicit files always load; the last one's
    // `skip-local-config-file` value wins among explicit files,
    // and the CLI flag wins over any of them (documented
    // simplification of Royale's peek order — see the doc).
    let mut explicit_skip_local: Option<bool> = None;
    // `ignore-parsing-problems` follows the same layering as
    // rules: explicit files (later wins), then local, then CLI.
    let mut ignore_from_config: Option<bool> = None;
    for path in &cli.load_config {
        if let Some(skip) = load_and_apply(path, &mut enabled, &mut ignore_from_config, stderr)? {
            explicit_skip_local = Some(skip);
        }
    }
    let skip_local = cli.skip_local_config_file || explicit_skip_local.unwrap_or(false);
    let local = config_dir.join("aslint-config.xml");
    if !skip_local && local.exists() {
        // A local file's own `skip-local-config-file` is parsed
        // (for errors) but cannot un-load itself (see the doc).
        load_and_apply(&local, &mut enabled, &mut ignore_from_config, stderr)?;
    }
    enabled.extend(enable);
    enabled.retain(|rule| !disable.contains(rule));
    let ignore_parsing_problems = cli
        .ignore_parsing_problems
        .unwrap_or_else(|| ignore_from_config.unwrap_or(false));
    Ok(LintOptions {
        enabled,
        ignore_parsing_problems,
    })
}

/// Load one config file, apply its rule toggles and its
/// `ignore-parsing-problems` value (later source wins), and
/// return its `skip-local-config-file` value if it set one.
fn load_and_apply(
    path: &Path,
    enabled: &mut BTreeSet<RuleId>,
    ignore: &mut Option<bool>,
    stderr: &mut dyn Write,
) -> Result<Option<bool>, ExitCode> {
    let cfg = load_config_file(path).map_err(|e| {
        config_problem(&e, stderr);
        ExitCode::from(2)
    })?;
    if let Some(value) = cfg.ignore_parsing_problems {
        *ignore = Some(value);
    }
    let skip_local = cfg.skip_local;
    apply_config(enabled, &cfg);
    Ok(skip_local)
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
fn parse_rule_names(values: &[String]) -> Result<Vec<RuleId>, String> {
    let mut rules = Vec::new();
    for value in values {
        for part in value.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match RuleId::from_name(part) {
                Some(rule) => rules.push(rule),
                None => return Err(part.to_string()),
            }
        }
    }
    Ok(rules)
}

fn run_cli(
    cli: &Cli,
    config_dir: &Path,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let opts = match build_options(cli, config_dir, stderr) {
        Ok(opts) => opts,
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
    if cli.paths.is_empty() {
        let _ = writeln!(
            stderr,
            "aslint: at least one PATH is required (or pass --list-rules)"
        );
        return ExitCode::from(2);
    }
    // Standard input is a single-file mode.
    if cli.paths.len() == 1 && cli.paths[0].as_os_str() == "-" {
        return run_stdin_mode(&opts, stdin, stdout, stderr);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut had_error = false;
    for path in &cli.paths {
        if let Err(message) = collect(path, &mut files) {
            let _ = writeln!(stderr, "aslint: {message}");
            had_error = true;
        }
    }
    if had_error {
        return ExitCode::from(2);
    }
    let mut findings = false;
    let mut fatal = false;
    for path in &files {
        let outcome = process_file(&opts, path, stdout, stderr);
        findings |= outcome.findings;
        fatal |= outcome.fatal;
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

fn process_file(
    opts: &LintOptions,
    path: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> FileOutcome {
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(err) => {
            let _ = writeln!(stderr, "{}: {err}", path.display());
            return FileOutcome {
                findings: false,
                fatal: true,
            };
        }
    };
    report_outcome(
        &path.display().to_string(),
        &lint_source(&src, opts),
        stdout,
    )
}

fn report(
    label: &str,
    result: &Result<Vec<Diagnostic>, crate::lint::ParseFailure>,
    stdout: &mut dyn Write,
) -> ExitCode {
    let outcome = report_outcome(label, result, stdout);
    exit_code(outcome.findings, outcome.fatal)
}

fn report_outcome(
    label: &str,
    result: &Result<Vec<Diagnostic>, crate::lint::ParseFailure>,
    stdout: &mut dyn Write,
) -> FileOutcome {
    match result {
        Ok(diags) => {
            for diag in diags {
                let _ = writeln!(stdout, "{}", diag.render(label));
            }
            FileOutcome {
                findings: !diags.is_empty(),
                fatal: false,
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

/// Expand one argument into `.as` files. An explicit non-`.as`
/// file is an error (MXML linting is a documented gap); inside a
/// directory only `.as` files are collected.
fn collect(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_dir() {
        collect_dir(path, out)
    } else if path.is_file() {
        if path.extension().is_some_and(|ext| ext == "as") {
            out.push(path.to_path_buf());
            Ok(())
        } else {
            Err(format!(
                "{}: unsupported file (only .as is linted)",
                path.display()
            ))
        }
    } else {
        Err(format!("{}: no such file or directory", path.display()))
    }
}

fn collect_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let read = std::fs::read_dir(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    for entry in read {
        let entry = entry.map_err(|err| format!("{}: {err}", dir.display()))?;
        entries.push(entry.path());
    }
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            collect_dir(&entry, out)?;
        } else if entry.extension().is_some_and(|ext| ext == "as") {
            out.push(entry);
        }
    }
    Ok(())
}
