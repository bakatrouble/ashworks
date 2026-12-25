//! Reference-shaped diagnostic rendering for CSS and `[Embed]` blocks
//! (shared by the CSS and MXML adapters).

use super::super::report;
use ash_resolve::Source;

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

/// Render one CSS diagnostic block (error or warning) for `CssAdapter`.
#[must_use]
pub fn generic_block(path: &str, lines: &[&str], diag: &ash_css::CssDiag) -> String {
    use ash_css::CheckLevel;
    report::generic(
        path,
        diag.line,
        diag.level == CheckLevel::Warning,
        &diag.message,
        lines,
    )
}

/// Render one SAC-level CSS error block (`logError(path, line, msg)`).
#[must_use]
pub fn css_error_block(path: &str, lines: &[&str], diag: &ash_css::CssDiag) -> String {
    report::error_line(path, diag.line, &diag.message, lines)
}

/// Fail the compile with pre-rendered CSS diagnostic blocks.
pub fn css_diagnostics_error(
    source: &Source,
    blocks: &[String],
    errors: usize,
) -> ash_resolve::CompileError {
    ash_resolve::CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: report::join_blocks(blocks),
        errors,
        records: Vec::new(),
    }
}
