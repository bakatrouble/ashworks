//! Reference-shaped diagnostic rendering for CSS and `[Embed]` blocks
//! (shared by the CSS and MXML adapters).

use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{ReportedCode, Source};

/// Excerpt line for a block (`FileUtil.readLine` semantics).
pub(crate) fn excerpt_for(lines: &[&str], line: u32) -> String {
    if line < 1 {
        return lines.first().copied().unwrap_or("").to_string();
    }
    lines
        .get(line as usize - 1)
        .copied()
        .unwrap_or("")
        .to_string()
}

/// Typed CSS diagnostic block (error or warning) for `CssAdapter`.
#[must_use]
pub(crate) fn generic_block_record(
    path: &str,
    lines: &[&str],
    diag: &ash_css::CssDiag,
) -> DiagnosticBlock {
    use ash_css::CheckLevel;
    DiagnosticBlock::generic(
        path,
        diag.line,
        diag.level == CheckLevel::Warning,
        &diag.message,
        lines,
    )
    .with_code(ReportedCode::Css)
}

/// Typed SAC-level CSS error block (`logError(path, line, msg)`).
#[must_use]
pub(crate) fn css_error_block_record(
    path: &str,
    lines: &[&str],
    diag: &ash_css::CssDiag,
) -> DiagnosticBlock {
    DiagnosticBlock::error_line(path, diag.line, &diag.message, lines).with_code(ReportedCode::Css)
}

/// Fail the compile with typed CSS diagnostic blocks.
pub fn css_diagnostics_error(
    source: &Source,
    blocks: &[DiagnosticBlock],
    errors: usize,
) -> ash_resolve::CompileError {
    let (body, records) = join_blocks(blocks);
    ash_resolve::CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors,
        records,
    }
}
