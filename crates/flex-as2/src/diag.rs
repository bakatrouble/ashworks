//! Structured diagnostics for the AS2 frontend.
//!
//! New code for this repository (FLEX-324); not derived from Rascal.
//! Rascal 0.3.6 renders errors with the `annotate-snippets` crate;
//! per the lead decision (`docs/workflow/as2-rascal-design.md` §12.2)
//! this crate instead emits structured records mirroring the
//! workspace-wide `flex_driver::structdiag::DiagnosticRecord` fields
//! (`file`, `line`, `column`, `severity`, `message`, `code`,
//! `target`) plus the byte `span` for LSP ranges. Conversion to
//! `DiagnosticRecord` / `flex_compiler::Diagnostic` happens in the
//! wiring crates (phase 4) — this leaf crate cannot depend on
//! `flex-driver` (it would create a cycle: flex-driver will depend
//! on flex-as2). Text rendering here emits the same header grammar
//! the repo's text diagnostics use
//! (`{path}({line}): col: {col} Error: {message}`, see
//! `crates/flex-driver/src/structdiag/parse.rs`) so our lines parse
//! back through `parse_text_diagnostics` unchanged.

use crate::span::Span;
use std::fmt::Write as _;

/// Diagnostic severity (`Error:` / `Warning:` header tokens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    /// Text token spelling (`"Error"` / `"Warning"`).
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
        }
    }

    /// Lowercase spelling for JSON-style renderers.
    #[must_use]
    pub const fn as_lowercase(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// One machine-readable diagnostic. Positions are `None` where the
/// source carried none — never fabricated.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    /// Source path as given by the caller.
    pub file: Option<String>,
    /// 1-based line, when positioned.
    pub line: Option<u32>,
    /// 1-based column (in chars), when positioned.
    pub column: Option<u32>,
    pub severity: Severity,
    pub message: String,
    /// Stable rule id stamped at the emission site
    /// (`flex-as2.lex`, `flex-as2.parse`, `flex-as2.resolve`, …).
    pub code: Option<String>,
    /// Byte span in the (BOM-stripped) source, when positioned.
    pub span: Option<Span>,
}

impl Diagnostic {
    /// Unpositioned error.
    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            file: None,
            line: None,
            column: None,
            severity: Severity::Error,
            message: message.into(),
            code: None,
            span: None,
        }
    }

    /// Positioned diagnostic: line/column derived from `source` at
    /// `span.start` (1-based line, 1-based char column).
    #[must_use]
    pub fn at(
        file: Option<String>,
        source: &str,
        span: Span,
        severity: Severity,
        message: impl Into<String>,
        code: Option<&str>,
    ) -> Self {
        let (line, column) = line_col(source, span.start);
        Self {
            file,
            line: Some(line),
            column: Some(column),
            severity,
            message: message.into(),
            code: code.map(str::to_string),
            span: Some(span),
        }
    }

    /// Attach a stable rule id.
    #[must_use]
    pub fn with_code(mut self, code: Option<String>) -> Self {
        self.code = code;
        self
    }

    /// Render the repo text header grammar, plus (when `source` and
    /// a span are present) the offending source line and a caret
    /// underline. Header shapes: `{file}({line}): col: {col} Error:
    /// {msg}`, `{file} Error: {msg}`, or bare `Error: {msg}`.
    #[must_use]
    pub fn render_text(&self, source: Option<&str>) -> String {
        let mut out = String::new();
        match (&self.file, self.line, self.column) {
            (Some(file), Some(line), Some(col)) => {
                let _ = writeln!(
                    out,
                    "{file}({line}): col: {col} {}: {}",
                    self.severity.as_str(),
                    self.message
                );
            }
            (Some(file), Some(line), None) => {
                let _ = writeln!(
                    out,
                    "{file}({line}) {}: {}",
                    self.severity.as_str(),
                    self.message
                );
            }
            (Some(file), None, None) => {
                let _ = writeln!(out, "{file} {}: {}", self.severity.as_str(), self.message);
            }
            _ => {
                let _ = writeln!(out, "{}: {}", self.severity.as_str(), self.message);
            }
        }
        if let (Some(src), Some(span)) = (source, self.span) {
            out.push_str(&excerpt_lines(src, span));
        }
        out
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.severity.as_str(), self.message)
    }
}

impl std::error::Error for Diagnostic {}

/// 1-based (line, char-column) of byte `offset` in `source`.
/// Offsets past EOF clamp to the end. `\r\n` counts as one line
/// break (the `\r` never starts a column in practice since spans
/// point at token starts).
#[must_use]
pub fn line_col(source: &str, offset: usize) -> (u32, u32) {
    let mut line = 1u32;
    let mut col = 1u32;
    let mut chars = source.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if i >= offset {
            break;
        }
        match ch {
            '\n' => {
                line += 1;
                col = 1;
            }
            // `\r\n` pair counts once, at the `\n`; a lone `\r`
            // counts as a break itself.
            '\r' => {
                let next_is_lf = matches!(chars.peek(), Some((_, '\n')));
                if !next_is_lf {
                    line += 1;
                    col = 1;
                }
            }
            _ => col += 1,
        }
    }
    (line, col)
}

/// The source line containing `span` plus a caret line under it.
/// Tab handling: tabs count as one column and are echoed as-is
/// (caret alignment is approximate on tabbed lines).
fn excerpt_lines(source: &str, span: Span) -> String {
    let start = span.start.min(source.len());
    let text = &source[..start];
    let line_start = text.rfind('\n').map_or(0, |i| i + 1);
    let line_end = source[start..]
        .find('\n')
        .map_or(source.len(), |i| start + i)
        .max(start);
    let line_text = source[line_start..line_end].trim_end_matches('\r');
    let col_chars = source[line_start..start].chars().count();
    let span_len = span.end.saturating_sub(span.start).max(1);
    // Clamp carets to the visible line.
    let visible = line_text.chars().count().saturating_sub(col_chars).max(1);
    let carets = span_len.min(visible).max(1);
    format!(
        "{line_text}\n{}{}\n",
        " ".repeat(col_chars),
        "^".repeat(carets)
    )
}
