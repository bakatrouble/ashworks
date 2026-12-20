//! `ashworks verify`: the ABC verifier front end (merged from the
//! former standalone `abc-verify` binary).
//!
//! Findings output and exit codes are the `ash-verify` library
//! runner's own (0 clean, 1 findings, 2 error); the one surface
//! addition over the former binary is a real `--help`/`-h`, which
//! prints the library's help text to stdout and exits 0. Every
//! other token is a file path, including hyphen-leading ones.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args as ClapArgs;

/// `ashworks verify` arguments: SWF files to scan, plus the
/// manual help flag (clap's own help stays disabled so
/// hyphen-leading file names keep working).
#[derive(Debug, ClapArgs)]
#[command(disable_help_flag = true, disable_version_flag = true)]
pub struct VerifyArgs {
    /// SWF files to verify.
    #[arg(value_name = "file.swf", allow_hyphen_values = true)]
    pub files: Vec<PathBuf>,

    /// Print help (the former binary had none) and exit 0.
    #[arg(short = 'h', long = "help", action = clap::ArgAction::Count)]
    pub help: u8,
}

/// Run `ashworks verify`: delegate to the `ash-verify` library runner.
pub(crate) fn run(
    args: &VerifyArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    if args.help > 0 {
        let _ = write!(stdout, "{}", abc_verify::HELP);
        return ExitCode::SUCCESS;
    }
    ExitCode::from(abc_verify::run(&args.files, stdout, stderr))
}
