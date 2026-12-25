//! Driver-failure -> reference-shaped stderr mapping: aggregate
//! (cap-bail / multi-failure settle) rendering plus the per-failure
//! shapes (pre-rendered, component-type, prolog, base-class, ASC).

use std::process::ExitCode;

use ash_resolve::{CompileError, SubCompilerFailureKind};

use super::diagnostics;

/// Map a driver failure to reference-shaped stderr (component-type split,
/// prolog rejection, base-class fold, ASC diagnostics) with the matching
/// exit code.
pub(crate) fn map_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: Vec<String>,
    max_errors: usize,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Aggregate failures (error-cap bail or multi-failure settle):
    // every recorded failure renders individually, in record order —
    // the reference logs each diagnostic as it is emitted, so no
    // recorded error collapses into the count. A cap bail also logs
    // the `tooManyErrors` info line plus how to lift the cap (the
    // errors past the cap were never generated).
    if let Some((count, recorded)) = error.recorded_failures() {
        if matches!(error, CompileError::TooManyErrors { .. }) {
            if count > 100 {
                let _ = writeln!(stdout, "Encountered too many errors!");
            }
            let _ = writeln!(
                stdout,
                "Rerun with --max-errors=0 to report every error individually."
            );
        }
        let mut total = 0_usize;
        for entry in recorded {
            let (body, entry_count, _) = render_driver_error(entry, target, text, Vec::new());
            total += entry_count;
            let _ = write!(stderr, "{body}");
        }
        return ExitCode::from(u8::try_from(total % 256).unwrap_or(u8::MAX));
    }
    let (body, count, too_many_info) = render_driver_error(error, target, text, pre_probe);
    // `CompilerAPI.tooManyErrors` (errorCount > 100,
    // `flex2/compiler/CompilerAPI.java:4851`): info line on stdout.
    // A lifted cap (`--max-errors=0`) suppresses it — nothing was
    // cut short.
    if too_many_info && count > 100 && max_errors <= 100 {
        let _ = writeln!(stdout, "Encountered too many errors!");
    }
    let _ = write!(stderr, "{body}");
    ExitCode::from(u8::try_from(count % 256).unwrap_or(u8::MAX))
}

/// Render one non-aggregate driver failure to its reference-shaped
/// stderr body (trailing newline included), its `Error:` count, and
/// whether the `tooManyErrors` info line applies to it.
fn render_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: Vec<String>,
) -> (String, usize, bool) {
    // Pre-rendered diagnostics (CSS / `[Embed]` / ASC syntax) print
    // verbatim with the reference exit rule (`Error:` count mod 256).
    if let CompileError::ReportedDiagnostics { body, errors, .. } = error {
        return (body.clone(), *errors, true);
    }
    let message = error.to_string();
    // `flex-mxml` codegen aborts on the first unresolvable component
    // while the reference reports every use site (`gfx-tags-tests`:
    // 3 errors, exit 3). The pre-driver probe already phrases each
    // site in the reference's per-case shape, so when it covers the
    // failing component the probe lines alone are emitted;
    // otherwise the driver's message is kept and the probe appends
    // the remaining sites.
    if let Some(name) = diagnostics::component_type_name(&message) {
        let type_marker = format!(": {name}.");
        let tag_marker = format!(":{name}>");
        let (hits, rest): (Vec<String>, Vec<String>) = pre_probe
            .into_iter()
            .partition(|line| line.contains(&type_marker) || line.contains(&tag_marker));
        let mut site_errors = if hits.is_empty() {
            vec![format!("{target}: Error: {message}")]
        } else {
            hits
        };
        site_errors.extend(rest);
        // Reference blocks are blank-line separated, no trailing
        // blank (`B1\n\nB2\n`).
        let count = site_errors.len();
        return (format!("{}\n", site_errors.join("\n\n")), count, false);
    }
    // Xerces `ContentIllegalInProlog` (`XMLDocumentScannerMMImpl.java:879`),
    // carried as a structured sub-compiler failure kind. The offending first
    // line and caret are rendered exactly as the reference prints them.
    if matches!(
        error,
        CompileError::SubCompilerFailed {
            kind: SubCompilerFailureKind::PrologRejected,
            ..
        }
    ) {
        let first = text.lines().next().unwrap_or("");
        return (
            format!("{target}(1): col: 1 Error: Content is not allowed in prolog.\n\n{first}\n^\n"),
            1,
            false,
        );
    }
    // `flex-mxml` root-tag rejection mirrors
    // `InterfaceCompiler.BaseClassNotFound` (no excerpt, no column
    // — the reference prints one line).
    if let Some(detail) = diagnostics::base_class_error(&message) {
        return (format!("{target}: Error: {detail}\n"), 1, false);
    }
    // `asc-frontend` usage analysis aborts the driver on the first
    // failing phase with that phase's strict-method errors and
    // unresolved imports joined into one message; the reference
    // reports method errors as `file(line): col:` blocks with
    // excerpts + carets first, then each import as its own
    // `Definition ... could not be found.` error (exit == count).
    // Excerpts for non-target files (sibling sources the failing unit
    // pulled) are read off disk relative to the invocation
    // directory, falling back to the target's own directory.
    let file_text = |path: &str| -> Option<String> {
        if path == target {
            return Some(text.to_string());
        }
        if let Ok(body) = std::fs::read_to_string(path) {
            return Some(body);
        }
        let base = std::path::Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())?;
        let sibling = std::path::Path::new(target).parent()?.join(base);
        std::fs::read_to_string(sibling).ok()
    };
    let mut typed = Vec::new();
    error.collect_reported_records(&mut typed);
    let semantic_records = !typed.is_empty()
        && typed
            .iter()
            .any(|record| record.code.as_deref() != Some("compiler-failure"));
    if semantic_records
        && let Some((body, count)) =
            super::asc_blocks::render_records(&typed, target, text, &file_text)
    {
        return (body, count, true);
    }
    if let Some((body, count)) =
        super::asc_blocks::render_asc_diagnostics(target, &message, text, &file_text)
    {
        return (body, count, true);
    }
    // Import-only messages are handled by `render_asc_diagnostics`
    // above (same bytes as the old per-import loop).
    (format!("{target}: Error: {message}\n"), 1, false)
}
