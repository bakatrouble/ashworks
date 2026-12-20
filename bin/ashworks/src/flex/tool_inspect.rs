//! `ashworks inspect`: the merged SWF/SWC inspection front end.
//!
//! The trailing argv is forwarded verbatim to the `ash-inspect`
//! library's own CLI (`swf_inspect::cli::run`), so `dump`/`diff`
//! auto-detect SWF vs SWC by magic bytes (`FWS`/`CWS`/`ZWS` vs `PK`
//! zip), the explicit `swc dump`/`swc diff` forms stay as aliases,
//! and usage text, error wording and exit codes (0 equal/ok,
//! 1 different, 2 error) are the library's own. No separate
//! `swf-inspect`/`swc-inspect` binaries exist any more.

use std::process::ExitCode;

use clap::Args as ClapArgs;

/// `ashworks inspect` arguments: the library CLI's argv, captured
/// wholesale (subcommand, files and leaf flags alike) so its own
/// parser keeps the exact acceptance and help behaviour.
#[derive(Debug, ClapArgs)]
#[command(disable_help_flag = true, disable_version_flag = true)]
pub struct InspectArgs {
    /// Trailing library argv (`dump`/`diff`/`linked`/`swc …`).
    #[arg(
        trailing_var_arg = true,
        allow_hyphen_values = true,
        value_name = "ARGS"
    )]
    pub argv: Vec<String>,
}

/// Run `ashworks inspect`: delegate to the `ash-inspect` library CLI.
pub(crate) fn run(
    args: &InspectArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    ExitCode::from(swf_inspect::cli::run(&args.argv, stdout, stderr))
}
