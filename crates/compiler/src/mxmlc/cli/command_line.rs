//! CLI argument parsing for `mxmlc` (split from [`super::driver`] for
//! the layout cap): clap failure mapping to reference-shaped lines.

use std::process::ExitCode;

use clap::Parser as _;

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::driver_typed::{DiagnosticCollector, collect_block};
use super::extract_dup_var;
use super::extract_unknown_var;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

/// Parse CLI args; on clap failure emit the reference `StartMessage` +
/// config-variable error and return the exit code.
pub(crate) fn parse_command_line(
    args: Vec<String>,
    append: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<MxmlcArgs, ExitCode> {
    let usage_error = |stdout: &mut dyn std::fmt::Write,
                       stderr: &mut dyn std::fmt::Write,
                       message: String| {
        let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
            .with_code(ReportedCode::Usage);
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
        collect_block(records, &block);
        Err(ExitCode::from(1))
    };
    // `AmbiguousParse`: `-compiler.locale en_US Hello.as` cannot be split
    // between the list option and the default file specs.
    if let Some(var) = ash_config::normalize::ambiguous_list_var(&args) {
        return usage_error(
            stdout,
            stderr,
            format!(
                "ambiguous argument list; unable to determine where '{var}' parameters end, and default 'file-specs' parameters begin.  Use '--' to terminate the parameter list, or perhaps use the '-{var}=val[,val]+' syntax instead."
            ),
        );
    }
    match MxmlcArgs::try_parse_from(std::iter::once("mxmlc".to_string()).chain(args)) {
        Ok(mut parsed) => {
            parsed.invocation.load_config_append = append;
            // `-define` arity is a CLI-parse error in the reference
            // (`IncorrectArgumentCount`, no `Loading` line): values that do
            // not split into exactly 2 comma parts fail before any config
            // file loads. Shape errors (`BadDefinition`) surface later at
            // commit time instead.
            for value in parsed.compiler.define_values() {
                let got = value
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .count();
                if got != 2 {
                    return usage_error(
                        stdout,
                        stderr,
                        format!(
                            "configuration variable 'compiler.define' expected 2 argument(s), got {got}"
                        ),
                    );
                }
            }
            Ok(parsed)
        }
        Err(e) => {
            let msg = e.render().to_string();
            // Duplicate single-set variables: clap reports
            // `cannot be used multiple times`; reference reports
            // `must only be set once` with `StartMessage`, exit 1.
            if msg.contains("cannot be used multiple times")
                && let Some(var) = extract_dup_var(&msg)
            {
                return usage_error(
                    stdout,
                    stderr,
                    format!("configuration variable '{var}' must only be set once"),
                );
            }
            let var = extract_unknown_var(&msg).unwrap_or_else(|| "?".to_string());
            usage_error(
                stdout,
                stderr,
                format!("unknown configuration variable '{var}'"),
            )
        }
    }
}
