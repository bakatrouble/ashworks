//! `asformat` command-line adapter: the clap argv surface
//! (spellings, help text, exit codes) for file/directory
//! formatting, delegating to the argv-free runner in
//! `flex_format::format_run` (FLEX-301). All behaviour —
//! config layering, per-file capture/replay, `--check` /
//! `--list-files` / `--write-files` modes — lives in the
//! library; this module only parses argv into
//! `flex_format::format_run::FormatRunParams` and renders
//! clap errors exactly as the pre-extraction binary did.

use clap::Parser;
use flex_format::format_run::FormatRunParams;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Format ActionScript 3 source files (`.as` token-stream;
/// `.mxml` via genco-xml lowering — see
/// `docs/workflow/formatter-linter.md`).
#[derive(Debug, Parser)]
#[expect(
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
    /// Statement semicolons: insert (Royale default), ignore
    /// (preserve as authored), or remove.
    #[arg(long, value_parser = ["insert", "ignore", "remove"])]
    semicolons: Option<String>,
    /// Load a formatter configuration file (repeatable; later
    /// files win for the same option).
    #[arg(long = "load-config", value_name = "PATH")]
    load_config: Vec<PathBuf>,
    /// Do not load a local `asformat-config.xml` from the
    /// working directory (explicit `--load-config` files
    /// still load).
    #[arg(long = "skip-local-config-file")]
    skip_local_config_file: bool,
    /// Worker threads for per-file formatting (0 or omitted:
    /// available parallelism capped at 16; 1: sequential).
    /// Per-file output is replayed in argument order, so
    /// results are identical for every value.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// `.as`/`.mxml` files or directories (searched recursively),
    /// or `-` for standard input (XML sniffed by leading `<`).
    #[arg(required = true, value_name = "PATH")]
    paths: Vec<PathBuf>,
}

impl From<&Cli> for FormatRunParams {
    fn from(cli: &Cli) -> Self {
        Self {
            write_files: cli.write_files,
            list_files: cli.list_files,
            check: cli.check,
            use_spaces: cli.use_spaces,
            tab_size: cli.tab_size,
            max_blank_lines: cli.max_blank_lines,
            no_final_newline: cli.no_final_newline,
            semicolons: cli.semicolons.clone(),
            load_config: cli.load_config.clone(),
            skip_local_config_file: cli.skip_local_config_file,
            threads: cli.threads,
            paths: cli.paths.clone(),
        }
    }
}

/// Run with an injected stdin (tests pass a cursor).
pub fn run_with_stdin(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    run_with_stdin_in_dir(args, stdin, stdout, stderr, Path::new("."))
}

/// Run with an injected stdin and config directory (the
/// local `asformat-config.xml` discovery root).
pub fn run_with_stdin_in_dir(
    args: &[String],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    config_dir: &Path,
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
    let params = FormatRunParams::from(&cli);
    flex_format::format_run::run_with_stdin_in_dir(&params, stdin, stdout, stderr, config_dir)
}

/// Run with the process's real stdin.
pub fn run(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> ExitCode {
    let mut stdin = std::io::stdin();
    let code = run_with_stdin(args, &mut stdin, &mut *stdout, &mut *stderr);
    crate::report_ids_stats(stderr);
    code
}
