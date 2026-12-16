//! `asformat` command line: file/directory formatting with
//! `--check`, `--list-files`, and `--write-files` (the modes Royale's
//! `asformat` documents). Production entry point is [`run`], wired to
//! real stdio by `main.rs`; [`run_with_stdin`] keeps tests honest.

use crate::{FormatOptions, format_mxml, format_source};
use clap::Parser;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Format ActionScript 3 source files (`.as` token-stream;
/// `.mxml` via genco-xml lowering — see
/// `docs/workflow/formatter-linter.md`).
#[derive(Debug, Parser)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one bool per clap flag; the struct mirrors the CLI surface"
)]
#[command(name = "asformat", version, about)]
struct Cli {
    /// Write formatted output back to each file.
    #[arg(short = 'w', long)]
    write_files: bool,
    /// List files whose formatting differs from the input.
    #[arg(short = 'l', long)]
    list_files: bool,
    /// Exit non-zero if any file would change; write nothing.
    #[arg(long)]
    check: bool,
    /// Indent with spaces instead of tabs.
    #[arg(long)]
    use_spaces: bool,
    /// Spaces per indent level (with `--use-spaces`).
    #[arg(long)]
    tab_size: Option<usize>,
    /// Maximum blank lines preserved between lines.
    #[arg(long)]
    max_blank_lines: Option<usize>,
    /// Do not end the output with a final newline.
    #[arg(long)]
    no_final_newline: bool,
    /// `.as`/`.mxml` files or directories (searched recursively),
    /// or `-` for standard input (XML sniffed by leading `<`).
    #[arg(required = true, value_name = "PATH")]
    paths: Vec<PathBuf>,
}

impl Cli {
    fn options(&self) -> FormatOptions {
        let mut opts = FormatOptions {
            use_spaces: self.use_spaces,
            insert_final_newline: !self.no_final_newline,
            ..FormatOptions::default()
        };
        if let Some(tab_size) = self.tab_size {
            opts.tab_size = tab_size;
        }
        if let Some(max_blank) = self.max_blank_lines {
            opts.max_blank_lines = max_blank;
        }
        opts
    }
}

/// Run with an injected stdin (tests pass a cursor).
pub fn run_with_stdin(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let cli = match Cli::try_parse_from(
        std::iter::once("asformat").chain(args.iter().map(String::as_str)),
    ) {
        Ok(cli) => cli,
        Err(err) => {
            let code = if err.use_stderr() { 2 } else { 0 };
            let _ = err.print();
            return ExitCode::from(code);
        }
    };
    run_cli(&cli, stdin, stdout, stderr)
}

/// Run with the process's real stdin.
pub fn run(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let mut stdin = std::io::stdin();
    run_with_stdin(args, &mut stdin, stdout, stderr)
}

fn run_cli(
    cli: &Cli,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let opts = cli.options();
    // Standard input is a single-file mode.
    if cli.paths.len() == 1 && cli.paths[0].as_os_str() == "-" {
        return run_stdin_mode(cli, &opts, stdin, stdout, stderr);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    let mut had_error = false;
    for path in &cli.paths {
        if let Err(message) = collect(path, &mut files) {
            let _ = writeln!(stderr, "asformat: {message}");
            had_error = true;
        }
    }
    if had_error {
        return ExitCode::from(1);
    }
    if !cli.write_files && !cli.check && files.len() != 1 {
        let _ = writeln!(
            stderr,
            "asformat: {} files given; pass --write-files or --check to format more than one file",
            files.len()
        );
        return ExitCode::from(1);
    }
    let mut any_changed = false;
    for path in &files {
        let outcome = process_file(cli, &opts, path, stdout, stderr);
        had_error |= outcome.had_error;
        any_changed |= outcome.changed;
    }
    if had_error || (cli.check && any_changed) {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}

fn run_stdin_mode(
    cli: &Cli,
    opts: &FormatOptions,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    if cli.write_files {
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
            if cli.list_files && changed {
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

fn process_file(
    cli: &Cli,
    opts: &FormatOptions,
    path: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> FileOutcome {
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(err) => {
            let _ = writeln!(stderr, "{}: {err}", path.display());
            return FileOutcome {
                had_error: true,
                changed: false,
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
            let _ = writeln!(stderr, "{}: {err}", path.display());
            return FileOutcome {
                had_error: true,
                changed: false,
            };
        }
    };
    let changed = formatted != src;
    if cli.list_files && changed {
        let _ = writeln!(stdout, "{}", path.display());
    }
    let mut had_error = false;
    if cli.write_files
        && !cli.check
        && changed
        && let Err(err) = std::fs::write(path, &formatted)
    {
        let _ = writeln!(stderr, "{}: {err}", path.display());
        had_error = true;
    } else if !cli.check && !cli.write_files {
        let _ = write!(stdout, "{formatted}");
    }
    FileOutcome { had_error, changed }
}

/// Expand one argument into `.as`/`.mxml` files. An explicit
/// file with any other extension is an error; inside a directory
/// only `.as`/`.mxml` files are collected.
fn collect(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_dir() {
        collect_dir(path, out)
    } else if path.is_file() {
        if formatted_ext(path) {
            out.push(path.to_path_buf());
            Ok(())
        } else {
            Err(format!(
                "{}: unsupported file (only .as and .mxml are formatted)",
                path.display()
            ))
        }
    } else {
        Err(format!("{}: no such file or directory", path.display()))
    }
}

fn formatted_ext(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "as" || ext == "mxml")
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
        } else if formatted_ext(&entry) {
            out.push(entry);
        }
    }
    Ok(())
}
