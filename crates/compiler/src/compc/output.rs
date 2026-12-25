//! Output-path handling: `-output` / `-directory=true`, `-link-report`
//! export failures and the SWC temporary-file creation failure.
//!
//! The archive writes `<output>.tmp` and then renames it; a missing
//! parent directory fails that creation. The failure is reported as
//! one clean diagnostic line and the run still exits 0 (functional
//! behavior preserved from the reference).

use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use crate::compc::args::CompcInvocation;
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

/// The configured output (`-output`), required by compc.
#[must_use]
pub fn output_path(args: &CompcInvocation) -> Option<PathBuf> {
    args.output.as_ref().map(PathBuf::from)
}

/// Display form for messages: relative paths inside the invocation
/// directory print without that prefix (the reference reports the configured
/// relative path); everything else prints as given.
#[must_use]
pub fn display_path(raw: &str) -> String {
    let path = Path::new(raw);
    if path.is_absolute() {
        if let Ok(cwd) = std::env::current_dir()
            && let Ok(stripped) = path.strip_prefix(&cwd)
        {
            return stripped.to_string_lossy().into_owned();
        }
        return raw.to_string();
    }
    raw.to_string()
}

/// `-link-report` target whose parent directory does not exist: the
/// reference writes the SWC, then fails the report export.
#[must_use]
pub fn bad_link_report(args: &CompcInvocation) -> Option<String> {
    let report = args.link_report.as_deref()?;
    let path = Path::new(report);
    let parent = path.parent()?;
    if parent.as_os_str().is_empty() || parent.is_dir() {
        return None;
    }
    Some(report.to_string())
}

/// Emit the reference export-failure line for an unwritable `-link-report`.
pub fn emit_link_report_failure(output: &str, report: &str, stderr: &mut dyn std::fmt::Write) {
    emit_link_report_failure_recorded(output, report, stderr, None);
}

/// [`emit_link_report_failure`] plus typed record collection.
pub(crate) fn emit_link_report_failure_recorded(
    output: &str,
    report: &str,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) {
    let block = DiagnosticBlock::pathless_error(format!(
        "unable to export SWC {}: : {} (No such file or directory)",
        display_path(output),
        report
    ))
    .with_code(ReportedCode::Output);
    let _ = write!(stderr, "{}", block.render());
    collect_block(records, &block);
}

/// `true` when the SWC temporary file's parent directory is missing.
#[must_use]
pub fn output_tmp_unwritable(args: &CompcInvocation) -> bool {
    if args.directory {
        return false;
    }
    let Some(output) = args.output.as_deref() else {
        return false;
    };
    let tmp = format!("{output}.tmp");
    let path = Path::new(&tmp);
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    !parent.as_os_str().is_empty() && !parent.is_dir()
}

/// Clean one-line diagnostic when the SWC temp file cannot be created
/// (missing parent directory). Exit-code contract is unchanged: callers
/// still return success, matching the reference's functional behavior.
pub fn emit_bad_output(args: &CompcInvocation, stderr: &mut dyn std::fmt::Write) {
    emit_bad_output_recorded(args, stderr, None);
}

/// [`emit_bad_output`] plus typed record collection.
pub(crate) fn emit_bad_output_recorded(
    args: &CompcInvocation,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) {
    let tmp = args
        .output
        .as_deref()
        .map_or_else(String::new, |o| format!("{o}.tmp"));
    let block = DiagnosticBlock::lower_error(format!(
        "cannot create output '{tmp}': No such file or directory"
    ))
    .with_code(ReportedCode::Output);
    let _ = write!(stderr, "{}", block.render());
    collect_block(records, &block);
}
