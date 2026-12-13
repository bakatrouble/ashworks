//! Output-path handling: `-output` / `-directory=true`, `-link-report`
//! export failures and the reference's Java stack trace when the SWC
//! temporary file cannot be created.
//!
//! Java `SwcDynamicArchive.save` writes `<output>.tmp` and then renames it;
//! a missing parent directory surfaces as an uncaught `FileNotFoundException`
//! at `Compc.main`, which the reference reports with a full stack trace and
//! still exits 0. The blessed corpus pins that text byte-for-byte.

use std::path::{Path, PathBuf};

use crate::args::CompcArgs;

/// The configured output (`-output`), required by compc.
#[must_use]
pub fn output_path(args: &CompcArgs) -> Option<PathBuf> {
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
pub fn bad_link_report(args: &CompcArgs) -> Option<String> {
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
    let _ = writeln!(
        stderr,
        "Error: unable to export SWC {}: : {} (No such file or directory)",
        display_path(output),
        report
    );
}

/// `true` when the SWC temporary file's parent directory is missing.
#[must_use]
pub fn output_tmp_unwritable(args: &CompcArgs) -> bool {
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

/// Exact `java.io.FileNotFoundException` trace the reference prints when the
/// SWC temp file cannot be opened (`flex2/compiler/swc/SwcDynamicArchive.java:143`).
pub fn emit_bad_output(args: &CompcArgs, stderr: &mut dyn std::fmt::Write) {
    let tmp = args
        .output
        .as_deref()
        .map_or_else(String::new, |o| format!("{o}.tmp"));
    let _ = writeln!(
        stderr,
        "java.io.FileNotFoundException: {tmp} (No such file or directory)\n\
         \tat java.io.FileOutputStream.open0(Native Method)\n\
         \tat java.io.FileOutputStream.open(FileOutputStream.java:270)\n\
         \tat java.io.FileOutputStream.<init>(FileOutputStream.java:213)\n\
         \tat java.io.FileOutputStream.<init>(FileOutputStream.java:162)\n\
         \tat flex2.compiler.swc.SwcDynamicArchive.save(SwcDynamicArchive.java:143)\n\
         \tat flex2.compiler.swc.Swc.save(Swc.java:435)\n\
         \tat flex2.compiler.swc.SwcCache.export(SwcCache.java:149)\n\
         \tat flex2.compiler.swc.SwcAPI.exportSwc(SwcAPI.java:323)\n\
         \tat flex2.compiler.swc.SwcAPI.exportSwc(SwcAPI.java:251)\n\
         \tat flex2.compiler.swc.SwcAPI.exportSwc(SwcAPI.java:243)\n\
         \tat flex2.compiler.swc.SwcAPI.exportSwc(SwcAPI.java:231)\n\
         \tat flex2.tools.Compc.compc(Compc.java:374)\n\
         \tat flex2.tools.Compc.compc(Compc.java:99)\n\
         \tat flex2.tools.Compc.main(Compc.java:65)"
    );
}
