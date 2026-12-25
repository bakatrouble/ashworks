//! MXML validation-error rendering (split from `mxml_model` for the
//! layout cap): positioned `{path}(line): Error:` blocks with excerpts,
//! and file-level `{path}: Error:` blocks for line 0.

use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{ReportedCode, Source};

/// Render positioned validation diagnostics as the reference does: `{path}(line): Error: {message}` plus the source-line excerpt, blank separated, exit == error count.
pub fn render_validation_errors(
    source: &Source,
    text: &str,
    errors: &[ash_mxml::r#gen::ValidationError],
) -> ash_resolve::CompileError {
    let path = super::embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::with_capacity(errors.len());
    for error in errors {
        // Line 0 is the file-level shape (`{path}: Error: {msg}`, no
        // excerpt — e.g. the language-version error above).
        let block = if error.line == 0 {
            DiagnosticBlock::file_error(&path, &error.message)
        } else {
            DiagnosticBlock::generic(
                &path,
                i32::try_from(error.line).unwrap_or(i32::MAX),
                false,
                &error.message,
                &lines,
            )
        }
        .with_code(ReportedCode::MxmlValidation);
        blocks.push(block);
    }
    let (body, records) = join_blocks(&blocks);
    ash_resolve::CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors: blocks.len(),
        records,
    }
}
