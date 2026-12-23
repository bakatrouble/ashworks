//! `-help`/`-version` early exits (split from [`super::driver`] for
//! the layout cap; behavior unchanged).

use std::process::ExitCode;

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::help::version_string;

/// Collect bare `-help word` values clap may have placed in file_specs
/// (space form): anything after `-help` that is not a flag is a keyword.
fn collect_help_keywords(raw: &[String], pos: usize, keywords: &mut Vec<String>) {
    for extra in &raw[pos + 1..] {
        if extra.starts_with('+') {
            break;
        }
        // `-debug` is keyword `debug` (leading dashes stripped
        // like `Mxmlc.processHelp`); a new `-flag=value` option
        // ends the keyword run.
        if extra.starts_with('-') {
            if extra.contains('=') {
                break;
            }
            let stripped = extra.trim_start_matches('-');
            if stripped.is_empty() {
                break;
            }
            keywords.push(stripped.to_string());
            continue;
        }
        keywords.push(extra.clone());
    }
}

/// `-help [keywords]` / `-version` early exits (`Mxmlc.processHelp`).
/// Returns `Some(code)` when the driver should stop.
pub(crate) fn early_exit(
    parsed: &MxmlcArgs,
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
) -> Option<ExitCode> {
    if !parsed.invocation.help.is_empty() || raw.iter().any(|a| a == "-help" || a == "--help") {
        let mut keywords: Vec<String> = parsed.invocation.help.clone();
        if keywords.is_empty()
            && let Some(pos) = raw.iter().position(|a| a == "-help" || a == "--help")
        {
            collect_help_keywords(raw, pos, &mut keywords);
        }
        let _ = write!(stdout, "{}", super::help::render_help(&keywords));
        return Some(ExitCode::SUCCESS);
    }
    if parsed.invocation.version {
        let _ = write!(stdout, "{}", version_string());
        return Some(ExitCode::SUCCESS);
    }
    None
}
