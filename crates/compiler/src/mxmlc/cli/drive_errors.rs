//! Driver-failure -> reference-shaped stderr mapping: aggregate
//! (cap-bail / multi-failure settle) rendering plus the per-failure
//! shapes (pre-rendered, component-type, prolog, base-class, ASC).

use std::process::ExitCode;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{
    CompileError, ReportedCode, ReportedRecord, ReportedSeverity, SubCompilerFailureKind,
};

use super::driver_typed::DiagnosticCollector;

/// Map a driver failure to reference-shaped stderr (component-type split,
/// prolog rejection, base-class fold, ASC diagnostics) with the matching
/// exit code, collecting every emitted record.
#[expect(
    clippy::too_many_arguments,
    reason = "failure mapping threads target, text, probe blocks, cap, writers and record sink"
)]
pub(crate) fn map_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: &[DiagnosticBlock],
    max_errors: usize,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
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
            let rendered = render_driver_error(entry, target, text, &[]);
            total += rendered.count;
            let _ = write!(stderr, "{}", rendered.body);
            if let Some(collector) = records {
                collector.extend(rendered.records);
            }
        }
        return ExitCode::from(u8::try_from(total % 256).unwrap_or(u8::MAX));
    }
    let rendered = render_driver_error(error, target, text, pre_probe);
    // `CompilerAPI.tooManyErrors` (errorCount > 100,
    // `flex2/compiler/CompilerAPI.java:4851`): info line on stdout.
    // A lifted cap (`--max-errors=0`) suppresses it — nothing was
    // cut short.
    if rendered.too_many_info && rendered.count > 100 && max_errors <= 100 {
        let _ = writeln!(stdout, "Encountered too many errors!");
    }
    let _ = write!(stderr, "{}", rendered.body);
    if let Some(collector) = records {
        collector.extend(rendered.records);
    }
    ExitCode::from(u8::try_from(rendered.count % 256).unwrap_or(u8::MAX))
}

/// Rendered driver failure: reference-shaped body, `Error:` count,
/// whether the `tooManyErrors` info line applies, and typed records.
struct Rendered {
    body: String,
    count: usize,
    too_many_info: bool,
    records: Vec<ReportedRecord>,
}

fn generic_record(target: &str, message: String) -> ReportedRecord {
    ReportedRecord {
        file: Some(target.to_string()),
        line: None,
        column: None,
        severity: ReportedSeverity::Error,
        message,
        code: Some(ReportedCode::CompilerFailure.as_str().to_string()),
        found: None,
        label: None,
        byte_span: None,
    }
}

/// Render one non-aggregate driver failure to its reference-shaped
/// stderr body (trailing newline included), its `Error:` count, and
/// whether the `tooManyErrors` info line applies to it.
#[expect(
    clippy::too_many_lines,
    reason = "one linear match over the reference driver failure shapes"
)]
fn render_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: &[DiagnosticBlock],
) -> Rendered {
    // Pre-rendered diagnostics (CSS / `[Embed]` / ASC syntax) print
    // verbatim with the reference exit rule (`Error:` count mod 256).
    if let CompileError::ReportedDiagnostics {
        body,
        errors,
        records,
        ..
    } = error
    {
        return Rendered {
            body: body.clone(),
            count: *errors,
            too_many_info: true,
            records: records.clone(),
        };
    }
    let message = error.to_string();
    // `flex-mxml` codegen aborts on the first unresolvable component
    // while the reference reports every use site (`gfx-tags-tests`:
    // 3 errors, exit 3). The pre-driver probe already phrases each
    // site in the reference's per-case shape, so when it covers the
    // failing component the probe lines alone are emitted;
    // otherwise the driver's message is kept and the probe appends
    // the remaining sites.
    if let Some(name) = super::diagnostics::component_type_name(&message) {
        let type_marker = format!(": {name}.");
        let tag_marker = format!(":{name}>");
        let mut hits: Vec<(String, ReportedRecord)> = Vec::new();
        let mut rest: Vec<(String, ReportedRecord)> = Vec::new();
        for block in pre_probe {
            let rendered = block.render();
            let line = rendered.strip_suffix('\n').unwrap_or(&rendered).to_string();
            let entry = (line, block.record().clone());
            if entry.0.contains(&type_marker) || entry.0.contains(&tag_marker) {
                hits.push(entry);
            } else {
                rest.push(entry);
            }
        }
        let mut site_errors: Vec<(String, ReportedRecord)> = if hits.is_empty() {
            vec![(
                format!("{target}: Error: {message}"),
                generic_record(target, message),
            )]
        } else {
            hits
        };
        site_errors.extend(rest);
        let count = site_errors.len();
        let records = site_errors.iter().map(|(_, r)| r.clone()).collect();
        let body: Vec<String> = site_errors.into_iter().map(|(line, _)| line).collect();
        return Rendered {
            body: format!("{}\n", body.join("\n\n")),
            count,
            too_many_info: false,
            records,
        };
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
        let block =
            DiagnosticBlock::asc_block(target, 1, 1, "Content is not allowed in prolog.", first)
                .with_code(ReportedCode::MxmlParse);
        let body = block.render();
        let record = block.into_record();
        return Rendered {
            body,
            count: 1,
            too_many_info: false,
            records: vec![record],
        };
    }
    // `flex-mxml` root-tag rejection mirrors
    // `InterfaceCompiler.BaseClassNotFound` (no excerpt, no column
    // — the reference prints one line).
    if let Some(detail) = super::diagnostics::base_class_error(&message) {
        let block = DiagnosticBlock::file_error(target, detail.to_string())
            .with_code(ReportedCode::CompilerFailure);
        let body = block.render();
        let record = block.into_record();
        return Rendered {
            body,
            count: 1,
            too_many_info: false,
            records: vec![record],
        };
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
        return Rendered {
            body,
            count,
            too_many_info: true,
            records: typed,
        };
    }
    let block =
        DiagnosticBlock::file_error(target, message).with_code(ReportedCode::CompilerFailure);
    let body = block.render();
    let record = block.into_record();
    Rendered {
        body,
        count: 1,
        too_many_info: false,
        records: vec![record],
    }
}
