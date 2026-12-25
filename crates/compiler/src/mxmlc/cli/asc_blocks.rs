//! Multi-line `file(line): col:` rendering for `asc-frontend`
//! strict diagnostics (reference stderr blocks with excerpts + carets).

use std::path::Path;

use ash_asc_semantics::semantics::validate::CheckDiagnostic;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

/// Convert an `asc-frontend` semantic check diagnostic into the typed
/// block shape its reference renderer emits.
#[must_use]
pub(crate) fn from_check_diagnostic(diag: &CheckDiagnostic) -> DiagnosticBlock {
    use ash_asc_semantics::semantics::validate::DiagKind;
    let block = match diag.kind {
        DiagKind::FileError => DiagnosticBlock::file_error(&diag.path, &diag.body),
        DiagKind::Error => {
            DiagnosticBlock::asc_block(&diag.path, diag.line, diag.col, &diag.body, &diag.excerpt)
        }
        DiagKind::LintWarning => {
            DiagnosticBlock::warn_col(&diag.path, diag.line, diag.col, &diag.body, &diag.excerpt)
        }
        DiagKind::ColonWarning => DiagnosticBlock::warn_col_colon(
            &diag.path,
            diag.line,
            diag.col,
            &diag.body,
            &diag.excerpt,
        ),
    };
    block.with_code(ReportedCode::Validation)
}

/// Render `SubCompilerFailed` records (ASC analyze diagnostics) with
/// the reference text shapes, deriving the text from the typed
/// records instead of the flattened message string.
#[must_use]
pub(crate) fn render_records(
    records: &[ash_resolve::ReportedRecord],
    target: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, usize)> {
    let mut blocks: Vec<String> = Vec::new();
    let mut plain = String::new();
    for record in records {
        if let (Some(line), Some(column)) = (record.line, record.column) {
            let file = record.file.as_deref().unwrap_or(target);
            let excerpt = record_excerpt(file, target, text, file_text, line);
            blocks.push(ash_as3::method_calls::render_block(
                &display_path(file),
                line,
                column,
                &record.message,
                &excerpt,
            ));
        } else {
            use std::fmt::Write as _;
            let _ = writeln!(plain, "{target}: Error: {}", record.message);
        }
    }
    if blocks.is_empty() && plain.is_empty() {
        return None;
    }
    let mut out = String::new();
    if !blocks.is_empty() {
        out.push_str(&blocks.join("\n\n"));
        out.push('\n');
        if !plain.is_empty() {
            out.push('\n');
        }
    }
    out.push_str(&plain);
    let count = blocks.len() + plain.lines().count();
    Some((out, count))
}

fn record_excerpt(
    file: &str,
    target: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
    line: u32,
) -> String {
    if file == target || file == display_path(target) {
        return text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string();
    }
    file_text(file)
        .as_deref()
        .and_then(|body| body.lines().nth(line.saturating_sub(1) as usize))
        .unwrap_or("")
        .to_string()
}

/// Block header path: the reference prints the absolute source path (the
/// harness masks the workdir to `<WORKDIR>`), so relative chunk names are
/// resolved against the invocation directory and lexically cleaned
/// (`./x.as` → `{cwd}/x.as`, never touching the filesystem).
pub(crate) fn display_path(file: &str) -> String {
    let path = Path::new(file);
    if path.is_absolute() {
        return file.to_string();
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let mut out = cwd;
    for part in path.components() {
        use std::path::Component;
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => {
                out.push(part);
            }
        }
    }
    out.to_string_lossy().into_owned()
}
