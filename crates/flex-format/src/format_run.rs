//! `asformat` runner (argv-free): the formatter front end
//! over typed parameters. The standalone `asformat` binary
//! (`bin/flex-fmt-cli`) and `flex fmt` (`bin/flex-cli`) are
//! thin clap adapters that build [`FormatRunParams`] and call
//! [`run`]/[`run_with_stdin`] here, so argv spellings, help
//! text, exit codes and output stay single-sourced in the
//! adapter while all behaviour lives in this library.

use crate::format_config::{apply_format_config, load_format_config_file};
use crate::{FormatOptions, format_mxml, format_source};
use flex_lint::par_files::{
    CapturedOutput, collect, indexed_parallel, resolve_threads, serial_buffered,
};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Typed `asformat` invocation parameters (the standalone
/// binary's flag surface, without clap): `--write-files`,
/// `--list-files`, `--check`, spacing options, config
/// loading, worker threads, and the file paths (`-` = stdin).
#[derive(Clone, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per standalone asformat flag; the struct mirrors the CLI surface"
)]
pub struct FormatRunParams {
    /// Write formatted output back to each file.
    pub write_files: bool,
    /// List files whose formatting differs from the input.
    pub list_files: bool,
    /// Exit non-zero if any file would change; write nothing.
    pub check: bool,
    /// Indent with spaces instead of tabs.
    pub use_spaces: bool,
    /// Spaces per indent level (with `use_spaces`).
    pub tab_size: Option<usize>,
    /// Maximum blank lines preserved between lines.
    pub max_blank_lines: Option<usize>,
    /// Do not end the output with a final newline.
    pub no_final_newline: bool,
    /// Statement semicolons: `insert` (Royale default),
    /// `ignore` (preserve as authored), or `remove`.
    pub semicolons: Option<String>,
    /// Load a formatter configuration file (repeatable; later
    /// files win for the same option).
    pub load_config: Vec<PathBuf>,
    /// Do not load a local `asformat-config.xml` from the
    /// working directory (explicit `load_config` files
    /// still load).
    pub skip_local_config_file: bool,
    /// Worker threads for per-file formatting (0 or omitted:
    /// available parallelism capped at 16; 1: sequential).
    /// Per-file output is replayed in argument order, so
    /// results are identical for every value.
    pub threads: Option<usize>,
    /// `.as`/`.mxml` files or directories (searched
    /// recursively), or `-` for standard input (XML sniffed
    /// by leading `<`).
    pub paths: Vec<PathBuf>,
}

/// Build the effective formatter options (FU15, mirroring
/// Royale's `Configurator` load order): defaults, explicit
/// `--load-config` files in order, local
/// `asformat-config.xml` unless skipped, then the command
/// line re-applied on top. Config problems are fatal
/// (exit 2), like the linter's.
fn build_format_options(
    cli: &FormatRunParams,
    config_dir: &Path,
    stderr: &mut dyn Write,
) -> Result<(FormatOptions, bool, bool), ExitCode> {
    fn config_problem(err: &crate::format_config::FormatConfigError, stderr: &mut dyn Write) {
        let _ = writeln!(stderr, "asformat: {err}");
    }
    let mut opts = FormatOptions::default();
    let mut write_files = cli.write_files;
    let mut list_files = cli.list_files;
    let mut explicit_skip_local: Option<bool> = None;
    for path in &cli.load_config {
        let cfg = load_format_config_file(path).map_err(|e| {
            config_problem(&e, stderr);
            ExitCode::from(2)
        })?;
        if let Some(skip) = cfg.skip_local {
            explicit_skip_local = Some(skip);
        }
        apply_format_config(&mut opts, &cfg, &mut write_files, &mut list_files);
    }
    let skip_local = cli.skip_local_config_file || explicit_skip_local.unwrap_or(false);
    if !skip_local {
        let local = config_dir.join("asformat-config.xml");
        if local.exists() {
            let cfg = load_format_config_file(&local).map_err(|e| {
                config_problem(&e, stderr);
                ExitCode::from(2)
            })?;
            apply_format_config(&mut opts, &cfg, &mut write_files, &mut list_files);
        }
    }
    if cli.use_spaces {
        opts.use_spaces = true;
    }
    if let Some(tab_size) = cli.tab_size {
        opts.tab_size = tab_size;
    }
    if let Some(max_blank) = cli.max_blank_lines {
        opts.max_blank_lines = max_blank;
    }
    if cli.no_final_newline {
        opts.insert_final_newline = false;
    }
    if let Some(mode) = &cli.semicolons {
        // Clap restricts the values; from_name cannot fail.
        opts.semicolons = crate::format::Semicolons::from_name(mode).unwrap_or_default();
    }
    Ok((opts, write_files, list_files))
}

/// Run with an injected stdin (tests pass a cursor).
pub fn run_with_stdin(
    cli: &FormatRunParams,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    run_with_stdin_in_dir(cli, stdin, stdout, stderr, Path::new("."))
}

/// Run with an injected stdin and config directory (the
/// local `asformat-config.xml` discovery root).
pub fn run_with_stdin_in_dir(
    cli: &FormatRunParams,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    config_dir: &Path,
) -> ExitCode {
    run_cli(cli, config_dir, stdin, stdout, stderr)
}

/// Run with the process's real stdin.
pub fn run(cli: &FormatRunParams, stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let mut stdin = std::io::stdin();
    run_with_stdin(cli, &mut stdin, stdout, stderr)
}

fn run_cli(
    cli: &FormatRunParams,
    config_dir: &Path,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let (opts, write_files, list_files) = match build_format_options(cli, config_dir, stderr) {
        Ok(values) => values,
        Err(code) => return code,
    };
    // Standard input is a single-file mode.
    if cli.paths.len() == 1 && cli.paths[0].as_os_str() == "-" {
        return run_stdin_mode(cli, &opts, write_files, list_files, stdin, stdout, stderr);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut had_error = false;
    for path in &cli.paths {
        if let Err(message) = collect(path, "are formatted", &mut files) {
            let _ = writeln!(stderr, "asformat: {message}");
            had_error = true;
        }
    }
    if had_error {
        return ExitCode::from(1);
    }
    if !write_files && !cli.check && files.len() != 1 {
        let _ = writeln!(
            stderr,
            "asformat: {} files given; pass --write-files or --check to format more than one file",
            files.len()
        );
        return ExitCode::from(1);
    }
    let mut any_changed = false;
    let threads = resolve_threads(cli.threads);
    let capture = |path: &Path| capture_file(&opts, cli.check, write_files, list_files, path);
    if let Some(captured) = indexed_parallel(&files, threads, capture) {
        // Parallel capture done; replay writes in argv order.
        for (path, captured) in files.iter().zip(captured) {
            let outcome = replay_file(path, captured, stdout, stderr);
            had_error |= outcome.had_error;
            any_changed |= outcome.changed;
        }
    } else {
        // Serial: capture+replay interleaved per file, so a
        // --write-files rewrite is re-read by a later
        // duplicate occurrence exactly as before (FLEX-236;
        // see `par_files`). On the resolved pool with
        // buffered writers (FLEX-253, `serial_buffered`).
        let (out_buf, err_buf, had_error2, changed2) =
            serial_buffered(&files, threads, |path, out, err| {
                let outcome = replay_file(
                    path,
                    capture_file(&opts, cli.check, write_files, list_files, path),
                    out,
                    err,
                );
                (outcome.had_error, outcome.changed)
            });
        let _ = stdout.write_all(&out_buf);
        let _ = stderr.write_all(&err_buf);
        had_error |= had_error2;
        any_changed |= changed2;
    }
    if had_error || (cli.check && any_changed) {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}

fn run_stdin_mode(
    cli: &FormatRunParams,
    opts: &FormatOptions,
    write_files: bool,
    list_files: bool,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    if write_files {
        let _ = writeln!(stderr, "asformat: --write-files cannot be used with stdin");
        return ExitCode::from(1);
    }
    let mut src = String::new();
    if let Err(err) = stdin.read_to_string(&mut src) {
        let _ = writeln!(stderr, "asformat: reading stdin: {err}");
        return ExitCode::from(1);
    }
    let formatted = if src.trim_start().starts_with('<') {
        format_mxml(&src, opts)
    } else {
        format_source(&src, opts)
    };
    match formatted {
        Ok(formatted) => {
            let changed = formatted != src;
            if list_files && changed {
                let _ = writeln!(stdout, "-");
            }
            if cli.check && changed {
                return ExitCode::from(1);
            }
            if !cli.check {
                let _ = write!(stdout, "{formatted}");
            }
            ExitCode::from(0)
        }
        Err(err) => {
            let _ = writeln!(stderr, "<stdin>: {err}");
            ExitCode::from(1)
        }
    }
}

/// What happened with one file.
struct FileOutcome {
    had_error: bool,
    changed: bool,
}

/// One file's captured result: its stdout/stderr bytes, its
/// outcome flags, and — under `--write-files` — the bytes
/// replay must write back (workers never write files; see
/// `par_files`).
struct CapturedFormat {
    output: CapturedOutput,
    had_error: bool,
    changed: bool,
    write_back: Option<String>,
}

/// Read and format one file, capturing everything the serial
/// loop would have emitted (minus the `--write-files`
/// write-back itself, which replay performs).
fn capture_file(
    opts: &FormatOptions,
    check: bool,
    write_files: bool,
    list_files: bool,
    path: &Path,
) -> CapturedFormat {
    let mut output = CapturedOutput::default();
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(err) => {
            let _ = writeln!(output.stderr, "{}: {err}", path.display());
            return CapturedFormat {
                output,
                had_error: true,
                changed: false,
                write_back: None,
            };
        }
    };
    let formatted = match if path.extension().is_some_and(|ext| ext == "mxml") {
        format_mxml(&src, opts)
    } else {
        format_source(&src, opts)
    } {
        Ok(formatted) => formatted,
        Err(err) => {
            let _ = writeln!(output.stderr, "{}: {err}", path.display());
            return CapturedFormat {
                output,
                had_error: true,
                changed: false,
                write_back: None,
            };
        }
    };
    let changed = formatted != src;
    if list_files && changed {
        let _ = writeln!(output.stdout, "{}", path.display());
    }
    let mut write_back = None;
    if write_files && !check && changed {
        write_back = Some(formatted);
    } else if !check && !write_files {
        let _ = write!(output.stdout, "{formatted}");
    }
    CapturedFormat {
        output,
        had_error: false,
        changed,
        write_back,
    }
}

/// Replay one capture to the real writers, in order, then
/// perform its deferred `--write-files` write-back (a
/// write failure reports on stderr at exactly this file's
/// position, as the serial loop did).
fn replay_file(
    path: &Path,
    captured: CapturedFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> FileOutcome {
    let CapturedFormat {
        output,
        mut had_error,
        changed,
        write_back,
    } = captured;
    output.replay(stdout, stderr);
    if let Some(formatted) = &write_back
        && let Err(err) = std::fs::write(path, formatted)
    {
        let _ = writeln!(stderr, "{}: {err}", path.display());
        had_error = true;
    }
    FileOutcome { had_error, changed }
}
