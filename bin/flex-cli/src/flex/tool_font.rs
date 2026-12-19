//! `flex font`: the modern front end for the legacy `fontswf`
//! tool (FLEX-308).
//!
//! The legacy option table is `flex_fontswf::args::parse`
//! (`-a`/`-alias`, `-o`/`-output`, `-u`/`-unicode-range`, `-3`,
//! `-4`, `-b`/`-bold`, `-i`/`-italic`, `-aaa`/`
//! -advanced-anti-aliasing`); the modern spellings below are
//! the same options in GNU form (shorts `-a`/`-o`/`-u`/`-b`/
//! `-i`/`-3`/`-4` kept). The parsed modern args become the
//! library's typed [`flex_fontswf::args::Args`] directly — no
//! argv round trip — and the run body mirrors
//! `flex_fontswf::run` (banner, read, build, warnings, write,
//! timing line; see that module) so text mode's stdout/stderr
//! and exit codes match the legacy tool apart from the elapsed
//! milliseconds value, which is wall-clock by construction.
//!
//! `--json` replaces stdout with one JSON document (`input`,
//! `output`, `alias`, `mode`, `warnings`, `elapsed_ms`); the
//! build warnings ride in the document instead of stderr.
//!
//! Unrepresented on the modern surface (listed explicitly):
//! the `-aaa` space-separated boolean form (`-aaa false` —
//! use `--advanced-anti-aliasing=false`), `--` spellings of
//! the one-letter shorts (clap shorts cover them), and the
//! legacy help text (clap `--help` instead).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Args as ClapArgs;
use flex_cli_kit::text_io::{absolute_path, io_strerror};

use super::kit_bridge;

/// `flex font` arguments.
#[derive(Debug, ClapArgs)]
pub struct FontArgs {
    /// Font file to convert (TTF/OTF/TTC/DFONT).
    #[arg(value_name = "FONT", required = true)]
    pub font: String,

    /// Font alias (the exported symbol name; defaults to the
    /// font family name).
    #[arg(short = 'a', long = "alias", value_name = "NAME")]
    pub alias: Option<String>,

    /// SWF output path (default: the input path with a `.swf`
    /// extension).
    #[arg(short = 'o', long = "output", value_name = "PATH")]
    pub output: Option<String>,

    /// Unicode character range (`U+0020-007F` form; default
    /// `*` includes all characters).
    #[arg(short = 'u', long = "unicode-range", value_name = "RANGE")]
    pub unicode_range: Option<String>,

    /// Generate a `DefineFont3` SWF tag (conflicts with
    /// `--define-font4`).
    #[arg(short = '3', long = "define-font3", conflicts_with = "define_font4")]
    pub define_font3: bool,

    /// Generate a `DefineFont4` (CFF) SWF tag (the legacy
    /// default when neither flag is given).
    #[arg(short = '4', long = "define-font4")]
    pub define_font4: bool,

    /// Treat the font as bold (`--bold[=true|false]`, bare
    /// means true).
    #[arg(
        short = 'b',
        long = "bold",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub bold: Option<bool>,

    /// Treat the font as italic (`--italic[=true|false]`,
    /// bare means true).
    #[arg(
        short = 'i',
        long = "italic",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub italic: Option<bool>,

    /// Advanced anti-aliasing for `DefineFont3` fonts
    /// (`--advanced-anti-aliasing[=true|false]`, bare means
    /// true; legacy `-aaa`).
    #[arg(
        long = "advanced-anti-aliasing",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub advanced_anti_aliasing: Option<bool>,

    /// Replace stdout with a JSON document (build warnings
    /// ride in the document).
    #[arg(long)]
    pub json: bool,

    /// Diagnostics render format (modern `flex` surface,
    /// FLEX-325; consumed by this front end, never forwarded
    /// to the library argv).
    #[arg(long = "diagnostics-format", value_name = "format", value_parser = ["pretty", "short", "json", "text"])]
    pub diagnostics_format: Option<String>,
}

/// The library's typed args for one modern invocation.
fn library_args(args: &FontArgs) -> flex_fontswf::args::Args {
    let mode = if args.define_font3 {
        flex_fontswf::args::FontMode::DefineFont3
    } else if args.define_font4 {
        flex_fontswf::args::FontMode::DefineFont4 { explicit: true }
    } else {
        flex_fontswf::args::FontMode::DefineFont4 { explicit: false }
    };
    flex_fontswf::args::Args {
        input: Some(args.font.clone()),
        alias: args.alias.clone(),
        output: args.output.clone(),
        unicode_range: args.unicode_range.clone(),
        mode,
        bold: args.bold,
        italic: args.italic,
        advanced_anti_aliasing: args.advanced_anti_aliasing,
        help: false,
    }
}

/// `-o` value, or the input path with its extension replaced by
/// `.swf` (the legacy default output naming).
fn output_path(input: &str, args: &flex_fontswf::args::Args) -> PathBuf {
    match &args.output {
        Some(path) => PathBuf::from(path),
        None => Path::new(input).with_extension("swf"),
    }
}

/// Run `flex font` over the typed library args (mirrors
/// `flex_fontswf::run`; see module docs).
pub(crate) fn run(
    args: &FontArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let (diag_format, diag_color) = diag.kit();
    let started = Instant::now();
    let parsed = library_args(args);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let json_error = |stdout: &mut dyn std::fmt::Write, message: &str| {
        kit_bridge::write_json_stdout(
            stdout,
            &serde_json::json!({
                "tool": "font",
                "success": false,
                "exit_code": 1,
                "input": args.font,
                "error": message,
            }),
        );
        ExitCode::from(1)
    };
    let Some(input) = parsed.input.clone() else {
        return ExitCode::from(1);
    };
    let bytes = match std::fs::read(&input) {
        Ok(bytes) => bytes,
        Err(e) => {
            let message = format!("{} ({})", input, io_strerror(&e));
            if args.json {
                return json_error(stdout, &message);
            }
            let _ = write!(stdout, "{}", flex_fontswf::help::BANNER);
            let _ = writeln!(
                stderr,
                "{}",
                flex_cli_kit::render_diagnostic(
                    &flex_cli_kit::Diagnostic::error(&message),
                    diag_format,
                    diag_color
                )
            );
            return ExitCode::from(1);
        }
    };
    if !args.json {
        let _ = writeln!(stdout, "{}", flex_fontswf::help::BANNER.trim_end());
        let _ = writeln!(stdout);
        let _ = writeln!(
            stdout,
            "Reading font from file:{}",
            absolute_path(&input, &cwd)
        );
    }
    match flex_fontswf::build::build_font_swf(&bytes, &parsed) {
        Ok(built) => {
            let output = output_path(&input, &parsed);
            if let Err(e) = std::fs::write(&output, &built.bytes) {
                let message = format!("{} ({})", output.display(), io_strerror(&e));
                if args.json {
                    return json_error(stdout, &message);
                }
                let _ = writeln!(
                    stderr,
                    "{}",
                    flex_cli_kit::render_diagnostic(
                        &flex_cli_kit::Diagnostic::error(&message),
                        diag_format,
                        diag_color
                    )
                );
                return ExitCode::from(1);
            }
            if args.json {
                kit_bridge::write_json_stdout(
                    stdout,
                    &serde_json::json!({
                        "tool": "font",
                        "success": true,
                        "exit_code": 0,
                        "input": input,
                        "output": output.display().to_string(),
                        "alias": built.alias,
                        "mode": if matches!(parsed.mode, flex_fontswf::args::FontMode::DefineFont3) {
                            "define-font3"
                        } else {
                            "define-font4"
                        },
                        "warnings": built.warnings,
                        "elapsed_ms": started.elapsed().as_millis(),
                    }),
                );
                return ExitCode::SUCCESS;
            }
            for warning in &built.warnings {
                let _ = writeln!(
                    stderr,
                    "{}",
                    flex_cli_kit::render_diagnostic(
                        &flex_cli_kit::Diagnostic::warning(warning),
                        diag_format,
                        diag_color
                    )
                );
            }
            let _ = writeln!(
                stdout,
                "Generated SWF at {} in {}ms",
                output.display(),
                started.elapsed().as_millis()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            if args.json {
                return json_error(stdout, &message);
            }
            let _ = writeln!(
                stderr,
                "{}",
                flex_cli_kit::render_diagnostic(
                    &flex_cli_kit::Diagnostic::error(&message),
                    diag_format,
                    diag_color
                )
            );
            ExitCode::from(1)
        }
    }
}
