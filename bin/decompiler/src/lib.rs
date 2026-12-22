// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-cli`: command-line front end over `ffdec-lib`
//! (the decompiler port). Thin [`run`] entry mirroring the
//! other workspace CLIs: argv without the program name in,
//! human/JSON text on the given writers, exit code out.
//!
//! Commands:
//! - `decompile`: SWF -> loose XFL project directory
//!   (`flash::xfl::export::export_package_with`).
//! - `check`: decompile-only validation of every ABC
//!   method body and every AVM1 action body (the
//!   corpus gap-hunt verb; `--json` emits exactly
//!   one JSON object line).
//! - `export-as3`: whole-SWF AS3 `.as` export
//!   (`flash::exporters::script::as3_script_exporter`).
//!
//! Exit codes: `0` success, `1` processing failure
//! (converter rejection, body errors, parse errors,
//! panics), `2` usage or I/O failure.
//!
//! Threads: `--threads N` selects the worker count for
//! batch decompile seams, for SWF-load tag resolution
//! (`Swf::from_bytes_with_threads`), and for the XFL
//! converter (AS3 pack + frame-script renders) and AS3
//! exporter (pack renders) via their settings seams.
//! Every seam always runs on a pool (`1` = pool of
//! one worker); `0` or omitted means the default
//! (available parallelism all available cores). Pool-build
//! failure panics immediately — no sequential
//! fallback paths.
//!
//! Progress (`decompile` only): indicatif
//! bars on a TTY, throttled plain stderr lines with
//! `--progress` when piped, silent otherwise. The
//! final stdout line is unchanged. `FFDEC_PROFILE`
//! additionally prints a per-phase wall/CPU timing
//! table to stderr.

pub mod check;
pub mod check_avm1;
pub mod decompile;
pub mod obfuscation;
pub mod progress;
pub mod warnings;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use ffdec_lib::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use ffdec_lib::flash::identifiers_deobfuscation::swf_rename::IdentifierRenameMode;

/// Parses a `--deobfuscate` level value
/// (`remove-dead-code` | `remove-traps`).
fn parse_deobfuscate_level(value: &str) -> Result<DeobfuscationLevel, String> {
    DeobfuscationLevel::from_cli_name(value).ok_or_else(|| {
        format!("invalid deobfuscation level '{value}' (expected remove-dead-code or remove-traps)")
    })
}

/// Parses a `--rename-identifiers` mode value
/// (`typenumber` | `randomword` | `heuristic`;
/// case-insensitive, mirroring Java's
/// `renameInvalidIdentifiers typeNumber|randomWord`).
fn parse_rename_mode(value: &str) -> Result<IdentifierRenameMode, String> {
    IdentifierRenameMode::from_cli_name(value).ok_or_else(|| {
        format!("invalid rename mode '{value}' (expected typenumber, randomword or heuristic)")
    })
}

/// Default worker count: available parallelism capped
/// at 16 (documented CLI default for `--threads`).
#[must_use]
pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// Resolves a `--threads` value: `0` (or omitted) is the
/// capped default, any other value passes through.
#[must_use]
pub fn resolve_threads(requested: Option<usize>) -> usize {
    match requested {
        Some(0) | None => default_threads(),
        Some(n) => n,
    }
}

use ffdec_lib::flash::abc::types::method_body::install_panic_message_hook;
/// Panic payload to a one-line message (shared ffdec-lib mapping).
pub(crate) use ffdec_lib::flash::abc::types::method_body::panic_message;

/// Collapses whitespace-control runs so a message fits
/// the one-line human summaries.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Top-level `ash-decompiler` command line.
#[derive(Debug, Parser)]
#[command(
    name = "ash-decompiler",
    version,
    about = "Decompile Flash SWF files (ffdec-lib port)",
    long_about = "Decompile Flash SWF files (ffdec-lib port).\n\nExamples:\n  ash-decompiler decompile movie.swf --output movie-xfl\n  ash-decompiler check movie.swf --json\n  ash-decompiler export-as3 movie.swf --output scripts",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// `ash-decompiler` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Decompile a SWF to a loose XFL project directory.
    Decompile {
        /// Input SWF file.
        swf: PathBuf,
        /// Output XFL project directory (created if needed).
        #[arg(long, value_name = "DIR")]
        output: PathBuf,
        /// Worker threads for batch decompile seams, SWF-load
        /// tag resolution, and the converter's AS3
        /// pack/frame-script batch renders (0 or omitted:
        /// available parallelism all available cores; 1: pool of
        /// one worker) via `XflExportSettings.threads`.
        #[arg(long, value_name = "N")]
        threads: Option<usize>,
        /// Use heuristic names (loop counters, type-based
        /// names, `count`, `event`, `result`) for unnamed AS3 locals
        /// instead of `_loc{reg}_` (opt-in; default off
        /// keeps the synthetic register names).
        #[arg(long)]
        heuristic_local_names: bool,
        /// Deobfuscate on export (opt-in; default off
        /// is byte-identical). Bare `--deobfuscate`
        /// means `remove-traps` (Java
        /// `Configuration.autoDeobfuscate`); use
        /// `--deobfuscate=remove-dead-code` or
        /// `--deobfuscate=remove-traps` to pick the
        /// level. Applies to AS3 trap removal and
        /// AS1/2 action deobfuscation.
        #[arg(
            long,
            num_args(0..=1),
            require_equals(true),
            default_missing_value = "remove-traps",
            value_name = "LEVEL",
            value_parser = parse_deobfuscate_level
        )]
        deobfuscate: Option<DeobfuscationLevel>,
        /// Rename invalid identifiers on load
        /// through one consistent name map
        /// (opt-in; default off is unchanged).
        /// Bare `--rename-identifiers` means
        /// `typenumber` (Java `RenameType.TYPENUMBER`,
        /// `renameInvalidIdentifiers`); use
        /// `=randomword` or `=heuristic` (readable
        /// names derived from SWF evidence).
        #[arg(
            long,
            num_args(0..=1),
            require_equals(true),
            default_missing_value = "typenumber",
            value_name = "MODE",
            value_parser = parse_rename_mode
        )]
        rename_identifiers: Option<IdentifierRenameMode>,
        /// Write the applied rename map as JSON
        /// (`{"old":"new",...}`) to this file for
        /// review (requires `--rename-identifiers`).
        #[arg(long, value_name = "FILE")]
        rename_map: Option<PathBuf>,
        /// Print every sloppy-ABC warning one per line to stderr.
        #[arg(long, short = 'v')]
        verbose: bool,
        /// Show progress on stderr (indicatif bars on a
        /// TTY; throttled plain phase/symbol lines when
        /// piped). Without this flag progress shows only
        /// on a TTY and stays silent when piped. The
        /// final stdout line is unchanged.
        #[arg(long)]
        progress: bool,
    },
    /// Validate a SWF by decompiling every ABC method body.
    Check {
        /// Input SWF file.
        swf: PathBuf,
        /// Worker threads for parallel body decompilation and
        /// SWF-load tag resolution (0 or omitted: available
        /// parallelism all available cores; 1: sequential; pool-build
        /// failure falls back to sequential with identical results).
        #[arg(long, value_name = "N")]
        threads: Option<usize>,
        /// Emit exactly one JSON object line instead of the
        /// human summary.
        #[arg(long)]
        json: bool,
        /// Print every sloppy-ABC warning one per line to stderr.
        #[arg(long, short = 'v')]
        verbose: bool,
    },
    /// Export all AS3 scripts of a SWF as `.as` files.
    ExportAs3 {
        /// Input SWF file.
        swf: PathBuf,
        /// Output directory for `.as` files (created if needed).
        #[arg(long, value_name = "DIR")]
        output: PathBuf,
        /// Worker threads for batch decompile seams, SWF-load
        /// tag resolution, and the exporter pack batch (0 or
        /// omitted: available parallelism all available cores; 1:
        /// sequential) via `ScriptExportSettings.threads`.
        #[arg(long, value_name = "N")]
        threads: Option<usize>,
        /// Use heuristic names (loop counters, type-based
        /// names, `count`, `event`, `result`) for unnamed AS3 locals
        /// instead of `_loc{reg}_` (opt-in; default off
        /// keeps the synthetic register names).
        #[arg(long)]
        heuristic_local_names: bool,
        /// Also write the embedded assets the
        /// `[Embed(source=...)]` headers reference
        /// (`ScriptExportSettings.export_embed`;
        /// opt-in, matching the Java default).
        #[arg(long)]
        export_embed: bool,
        /// Deobfuscate on export (opt-in; default off
        /// is byte-identical). Bare `--deobfuscate`
        /// means `remove-traps` (Java
        /// `Configuration.autoDeobfuscate`); use
        /// `--deobfuscate=remove-dead-code` or
        /// `--deobfuscate=remove-traps` to pick the
        /// level. Applies to AS3 trap removal and
        /// AS1/2 action deobfuscation.
        #[arg(
            long,
            num_args(0..=1),
            require_equals(true),
            default_missing_value = "remove-traps",
            value_name = "LEVEL",
            value_parser = parse_deobfuscate_level
        )]
        deobfuscate: Option<DeobfuscationLevel>,
        /// Rename invalid identifiers on load
        /// through one consistent name map
        /// (opt-in; default off is unchanged).
        /// Bare `--rename-identifiers` means
        /// `typenumber` (Java `RenameType.TYPENUMBER`);
        /// use `=randomword` or `=heuristic`.
        #[arg(
            long,
            num_args(0..=1),
            require_equals(true),
            default_missing_value = "typenumber",
            value_name = "MODE",
            value_parser = parse_rename_mode
        )]
        rename_identifiers: Option<IdentifierRenameMode>,
        /// Write the applied rename map as JSON
        /// to this file (requires
        /// `--rename-identifiers`).
        #[arg(long, value_name = "FILE")]
        rename_map: Option<PathBuf>,
        /// Print every sloppy-ABC warning one per line to stderr.
        #[arg(long, short = 'v')]
        verbose: bool,
    },
}

/// Runs one `ash-decompiler` invocation (argv without the program
/// name) writing to the given streams.
pub fn run(
    args: &[String],
    stdout: &mut impl std::fmt::Write,
    stderr: &mut impl std::fmt::Write,
) -> ExitCode {
    install_panic_message_hook();
    run_inner(args, stdout, stderr)
}

fn run_inner(
    args: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let full = std::iter::once("ash-decompiler".to_string()).chain(args.iter().cloned());
    let cli = match Cli::try_parse_from(full) {
        Ok(cli) => cli,
        Err(error) => {
            use clap::error::ErrorKind;
            let kind = error.kind();
            let rendered = error.render().to_string();
            return match kind {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(stdout, "{rendered}");
                    ExitCode::SUCCESS
                }
                _ => {
                    let _ = write!(stderr, "{rendered}");
                    ExitCode::from(2)
                }
            };
        }
    };
    match cli.command {
        Command::Decompile {
            swf,
            output,
            threads,
            heuristic_local_names,
            deobfuscate,
            rename_identifiers,
            rename_map,
            verbose,
            progress,
        } => decompile::run_decompile(
            &swf,
            &output,
            resolve_threads(threads),
            heuristic_local_names,
            deobfuscate,
            rename_identifiers,
            rename_map.as_deref(),
            verbose,
            progress,
            stdout,
            stderr,
        ),
        Command::Check {
            swf,
            threads,
            json,
            verbose,
        } => check::run_check(
            &swf,
            resolve_threads(threads),
            json,
            verbose,
            stdout,
            stderr,
        ),
        Command::ExportAs3 {
            swf,
            output,
            threads,
            heuristic_local_names,
            export_embed,
            deobfuscate,
            rename_identifiers,
            rename_map,
            verbose,
        } => decompile::run_export_as3(
            &swf,
            &output,
            resolve_threads(threads),
            heuristic_local_names,
            export_embed,
            deobfuscate,
            rename_identifiers,
            rename_map.as_deref(),
            verbose,
            stdout,
            stderr,
        ),
    }
}
