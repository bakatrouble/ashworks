//! `ashworks digest`: the modern front end for the legacy `digest`
//! tool.
//!
//! The legacy variable table is `flex_digest::config::VARS`
//! (`digest.rsl-file` is the default argument, `digest.swc-path`
//! and the hidden `digest.signed` are leaf-aliased `rsl-file` /
//! `swc-path` / `signed`); the modern spellings below are the
//! GNU forms of those same leaf names, derived from that table
//! — one spelling set, two surfaces. The clap args translate
//! to the library's canonical legacy argv (`-swc-path=…`,
//! `-signed=…`, the RSL as the trailing default argument, so
//! the library's interspersed-default rule cannot trip) and
//! run the `flex-digest` library itself, so config errors,
//! the silent-swallow paths, output text and exit codes are
//! the legacy tool's own.
//!
//! `--json` replaces stdout with one JSON document
//! (`rsl_file`, `swc_path`, `signed`, `updated`, `swc_location`);
//! stderr diagnostics forward verbatim.
//!
//! Legacy argv (single-dash or dotted spellings, `+token`
//! definitions, `-help`/`-version` triggers, space-separated
//! boolean values) is forwarded verbatim to the library by
//! [`run_legacy`] whenever `is_legacy_argv` detects legacy forms (`flex::legacy`), so
//! the former standalone `digest` binary's full surface
//! keeps working under this subcommand; the modern GNU
//! spellings above parse here as before.

use std::process::ExitCode;

use clap::Args as ClapArgs;

use super::kit_bridge;

/// `ashworks digest` arguments.
#[derive(Debug, ClapArgs)]
pub struct DigestArgs {
    /// RSL file to compute the SHA-256 digest of (the legacy
    /// default argument, `digest.rsl-file`).
    #[arg(value_name = "RSL-FILE", required = true)]
    pub rsl_file: String,

    /// SWC file or directory whose `catalog.xml` digest is
    /// updated (legacy `-swc-path`, `digest.swc-path`).
    #[arg(long = "swc-path", value_name = "PATH", required = true)]
    pub swc_path: String,

    /// Mark the digest as signed (legacy hidden `-signed`;
    /// bare `--signed` means true, the value needs `=`).
    #[arg(
        long = "signed",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub signed: Option<bool>,

    /// Replace stdout with a JSON document (stderr diagnostics
    /// are forwarded verbatim).
    #[arg(long)]
    pub json: bool,

    /// Diagnostics render format (modern `ashworks` surface,
    /// ; consumed by this front end, never forwarded
    /// to the library argv).
    #[arg(long = "diagnostics-format", value_name = "format", value_parser = ["pretty", "short", "json", "text"])]
    pub diagnostics_format: Option<String>,
}

/// The legacy argv equivalent of the modern args (canonical
/// `=` forms, default argument last).
fn legacy_argv(args: &DigestArgs) -> Vec<String> {
    let mut translated = vec![format!("-swc-path={}", args.swc_path)];
    if let Some(signed) = args.signed {
        translated.push(format!("-signed={signed}"));
    }
    translated.push(args.rsl_file.clone());
    translated
}

/// Run legacy `digest` argv verbatim over the `flex-digest`
/// library (the former standalone binary's exact surface,
/// in legacy diagnostics rendering).
pub(crate) fn run_legacy(
    argv: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let code = kit_bridge::run_kit(flex_digest::run, argv, stdout, stderr, diag);
    kit_bridge::report_ids_stats(stderr);
    code
}

/// Run `ashworks digest`: delegate to the `flex-digest` library
/// over the translated legacy argv.
pub(crate) fn run(
    args: &DigestArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let code = run_modern(args, stdout, stderr, diag);
    kit_bridge::report_ids_stats(stderr);
    code
}

fn run_modern(
    args: &DigestArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let translated = legacy_argv(args);
    if !args.json {
        return kit_bridge::run_kit(flex_digest::run, &translated, stdout, stderr, diag);
    }
    let (code, captured_out, captured_err) =
        kit_bridge::capture_kit(flex_digest::run, &translated, diag);
    let _ = write!(stderr, "{captured_err}");
    let updated_line = captured_out
        .lines()
        .find(|line| line.starts_with("Digest information was updated in "));
    let location = updated_line
        .and_then(|line| line.strip_prefix("Digest information was updated in "))
        .map(str::to_string);
    kit_bridge::write_json_stdout(
        stdout,
        &serde_json::json!({
            "tool": "digest",
            "success": code == 0,
            "exit_code": code,
            "rsl_file": args.rsl_file,
            "swc_path": args.swc_path,
            "signed": args.signed.unwrap_or(false),
            "updated": location.is_some(),
            "swc_location": location,
        }),
    );
    ExitCode::from(code)
}
