//! Legacy `asdoc` adapter: the
//! documentation pipeline — config layering, validation,
//! SWC loading, selection/extraction and output emission —
//! lives in the `flex-asdoc` library crate behind
//! `ash_asdoc::generate`. This module is the historical
//! binary's front end only: the `+token` argv scan
//! ([`config`]), the clap argv grammar ([`args`] /
//! [`java_flags`]), the reference help/version text
//! ([`help`]), and rendering the library's
//! `ash_asdoc::Outcome` to the reference stderr shapes
//! and exit codes. Behavior map and Java citations live
//! in.

pub mod args;
pub mod config;
pub mod help;
pub mod help_vars;
pub(crate) mod java_flags;

use std::process::ExitCode;

/// Run one `asdoc` invocation writing to the given streams.
pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let (filtered, custom_tokens) = match config::extract_plus_tokens(raw) {
        Ok(pair) => pair,
        Err(name) => {
            return config_error_exit(
                &format!("command line: Error: no value provided for token '{name}'"),
                stdout,
                stderr,
            );
        }
    };
    let parsed = match args::parse(&filtered) {
        Ok(parsed) => parsed,
        Err(error) => {
            let _ = write!(stdout, "{}", help::start_message());
            let _ = write!(stderr, "{}", error.line);
            return ExitCode::from(1);
        }
    };
    if parsed.version {
        let _ = write!(stdout, "{}", help::version_string());
        return ExitCode::SUCCESS;
    }
    if parsed.help_present {
        let keywords = help::help_keywords(&parsed.help_keywords);
        let _ = write!(
            stdout,
            "{}\n\n{}",
            help::HELP_START_MESSAGE,
            help::usage(&keywords)
        );
        let _ = writeln!(stdout);
        return ExitCode::SUCCESS;
    }
    match ash_asdoc::generate(&parsed.config, &custom_tokens, stdout, stderr) {
        ash_asdoc::Outcome::Success => ExitCode::SUCCESS,
        ash_asdoc::Outcome::ConfigError(line) => config_error_exit(&line, stdout, stderr),
        ash_asdoc::Outcome::LoadError(message) => {
            let _ = writeln!(stderr, "Error: {message}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        ash_asdoc::Outcome::CompileError(line) => {
            let _ = writeln!(stderr, "{line}");
            let _ = writeln!(stderr);
            ExitCode::from(1)
        }
        ash_asdoc::Outcome::Aborted(count) => {
            ExitCode::from(u8::try_from(count).unwrap_or(u8::MAX))
        }
        ash_asdoc::Outcome::OutputError { error, warnings } => {
            let _ = writeln!(stderr, "Error: {error}");
            for warning in &warnings {
                let _ = writeln!(stderr, "Warning: {warning}");
                let _ = writeln!(stderr);
            }
            ExitCode::from(1)
        }
    }
}

fn config_error_exit(
    line: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let _ = write!(stdout, "{}", help::start_message());
    let _ = writeln!(stderr, "{line}");
    let _ = write!(stderr, "{}", help::HELP_SUFFIX);
    ExitCode::from(1)
}
