//! Typed diagnostic blocks: one `ReportedRecord` plus the legacy
//! `ConsoleLogger` rendering shape. Text is rendered from the record
//! (`DiagnosticBlock::render`), so producers carry the record and the
//! legacy bytes stay derived from the single structured source.

use ash_resolve::{ReportedCode, ReportedRecord, ReportedSeverity};

use crate::report::caret_for;

mod builders;

pub use builders::{join_blocks, push_blocks, render_blocks};

/// Legacy `ConsoleLogger` block shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockStyle {
    /// `{path}({line}):  {level}: {msg}\n\n{excerpt}\n` (two spaces).
    ErrorLine,
    /// `{path}({line}): {level}: {msg}\n\n{excerpt}\n`.
    Generic,
    /// `{path}({line}): col: {col} {level}: {msg}\n\n{excerpt}\n{caret}\n`.
    AscBlock,
    /// `{path}({line}): col: {col} Warning: {msg}` + excerpt + caret.
    WarnCol,
    /// `{path}({line}): col: {col}: Warning: {msg}` + excerpt + caret.
    WarnColColon,
    /// `{path}({line}): col: {col}: Error: {msg}` + excerpt + caret
    /// (without column: `{path}({line}): Error: {msg}` + excerpt).
    EmbedBlock,
    /// `{path}: {level}: {msg}\n`.
    FileError,
    /// `{path}: {level}: {msg}` (unit diagnostics, which callers
    /// print with a trailing newline).
    FileLine,
    /// `{level}: {msg}\n`.
    Pathless,
    /// `{level}: {msg}` (callers print with a trailing newline).
    PathlessLine,
    /// `{path}({line}): Error: Error parsing stylesheet: {path}` +
    /// excerpt, or `{path}: Error: Error parsing stylesheet: {path}`.
    StylesheetParse,
    /// Generated-code diagnostic form: `{path}\n\nError: {message}\n`.
    GeneratedCode,
    /// Bare `{line}: {message}` line (CSS parse warnings stored as
    /// unit diagnostics, no trailing newline).
    LineMessage,
    /// `{path}({line}): {level}: {msg}` (no trailing newline; converter
    /// warnings printed with `writeln!`).
    FilePositionedLine,
    /// Lowercase `warning: {msg}\n` (non-diagnostic-token CLI notices).
    LowerWarning,
    /// Lowercase `error: {msg}\n`.
    LowerError,
}

/// One typed diagnostic block: record plus the metadata needed to
/// render the legacy text from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticBlock {
    pub record: ReportedRecord,
    style: BlockStyle,
    /// Exact printed line (may be `<= 0` for position-free sentinels);
    /// `None` when the shape carries no line.
    line: Option<i32>,
    excerpt: Option<String>,
    /// Header path when it is not the record's `file` (generated-code
    /// form keeps the unit path in the header while the record stays
    /// position-free).
    header_path: Option<String>,
    /// Raw non-diagnostic trace line emitted before the block (embed
    /// transcoder prefixes).
    prefix: Option<String>,
}

impl DiagnosticBlock {
    /// Assemble a block from an explicit record and shape metadata.
    #[must_use]
    pub fn new(
        style: BlockStyle,
        record: ReportedRecord,
        line: Option<i32>,
        excerpt: Option<String>,
    ) -> Self {
        Self {
            record,
            style,
            line,
            excerpt,
            header_path: None,
            prefix: None,
        }
    }

    /// The typed record this block carries.
    #[must_use]
    pub fn record(&self) -> &ReportedRecord {
        &self.record
    }

    /// Consume the block, yielding its record.
    #[must_use]
    pub fn into_record(self) -> ReportedRecord {
        self.record
    }

    /// Attach/override the stable rule id.
    #[must_use]
    pub fn with_code(mut self, code: ReportedCode) -> Self {
        self.record.code = Some(code.as_str().to_string());
        self
    }

    /// Override the stable rule id with an explicit string.
    #[must_use]
    pub fn with_code_id(mut self, code: Option<String>) -> Self {
        self.record.code = code;
        self
    }

    /// Attach the offending source character.
    #[must_use]
    pub fn with_found(mut self, found: Option<char>) -> Self {
        self.record.found = found;
        self
    }

    /// Attach a byte span when the producer knows it.
    #[must_use]
    pub fn with_span(mut self, start: usize, end: usize) -> Self {
        self.record.byte_span = Some((start, end));
        self
    }

    /// Attach a span label.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.record.label = Some(label.into());
        self
    }

    /// Attach a raw trace prefix line.
    #[must_use]
    pub fn with_prefix(mut self, prefix: Option<String>) -> Self {
        self.prefix = prefix;
        self
    }

    /// Render this block's legacy text from the record.
    #[must_use]
    pub fn render(&self) -> String {
        let lines = self.render_lines();
        match &self.prefix {
            Some(prefix) => format!("{prefix}\n{lines}"),
            None => lines,
        }
    }

    /// Consume the block into a unit diagnostic (rendered text plus
    /// the typed record it was rendered from).
    #[must_use]
    pub fn into_unit_diag(self) -> ash_resolve::Diagnostic {
        let text = self.render();
        ash_resolve::Diagnostic::with_record(text, self.record)
    }

    /// Clone the block into a unit diagnostic.
    #[must_use]
    pub fn unit_diag(&self) -> ash_resolve::Diagnostic {
        ash_resolve::Diagnostic::with_record(self.render(), self.record.clone())
    }

    /// Positioned single-line diagnostic without a trailing newline.
    #[must_use]
    pub fn file_positioned_line(
        path: &str,
        line: u32,
        severity: ReportedSeverity,
        message: impl Into<String>,
    ) -> Self {
        let message = message.into();
        let record = ReportedRecord {
            file: Some(path.to_string()),
            line: (line > 0).then_some(line),
            column: None,
            severity,
            message,
            code: Some(ReportedCode::Diagnostic.as_str().to_string()),
            found: None,
            label: None,
            byte_span: None,
        };
        Self {
            record,
            style: BlockStyle::FilePositionedLine,
            line: Some(i32::try_from(line).unwrap_or(i32::MAX)),
            excerpt: None,
            header_path: None,
            prefix: None,
        }
    }

    /// Lowercase `warning: {message}\n` line.
    #[must_use]
    pub fn lower_warning(message: impl Into<String>) -> Self {
        Self::lower_line(ReportedSeverity::Warning, BlockStyle::LowerWarning, message)
    }

    /// Lowercase `error: {message}\n` line.
    #[must_use]
    pub fn lower_error(message: impl Into<String>) -> Self {
        Self::lower_line(ReportedSeverity::Error, BlockStyle::LowerError, message)
    }

    fn lower_line(
        severity: ReportedSeverity,
        style: BlockStyle,
        message: impl Into<String>,
    ) -> Self {
        Self {
            record: ReportedRecord {
                file: None,
                line: None,
                column: None,
                severity,
                message: message.into(),
                code: Some(ReportedCode::Diagnostic.as_str().to_string()),
                found: None,
                label: None,
                byte_span: None,
            },
            style,
            line: None,
            excerpt: None,
            header_path: None,
            prefix: None,
        }
    }

    fn render_lines(&self) -> String {
        let path = self
            .header_path
            .as_deref()
            .or(self.record.file.as_deref())
            .unwrap_or("");
        let message = &self.record.message;
        let level = match self.record.severity {
            ReportedSeverity::Error => "Error",
            ReportedSeverity::Warning => "Warning",
        };
        let line = self.line.unwrap_or(0);
        let col = self.record.column.unwrap_or(0);
        let excerpt = self.excerpt.as_deref().unwrap_or("");
        match self.style {
            BlockStyle::ErrorLine => {
                format!("{path}({line}):  {level}: {message}\n\n{excerpt}\n")
            }
            BlockStyle::Generic => {
                format!("{path}({line}): {level}: {message}\n\n{excerpt}\n")
            }
            BlockStyle::AscBlock => {
                let caret = caret_for(excerpt, col);
                format!("{path}({line}): col: {col} {level}: {message}\n\n{excerpt}\n{caret}\n")
            }
            BlockStyle::WarnCol => {
                let caret = caret_for(excerpt, col);
                format!("{path}({line}): col: {col} Warning: {message}\n\n{excerpt}\n{caret}\n")
            }
            BlockStyle::WarnColColon => {
                let caret = caret_for(excerpt, col);
                format!("{path}({line}): col: {col}: Warning: {message}\n\n{excerpt}\n{caret}\n")
            }
            BlockStyle::EmbedBlock => {
                if self.record.column.is_some() {
                    let caret = caret_for(excerpt, col);
                    format!("{path}({line}): col: {col}: Error: {message}\n\n{excerpt}\n{caret}\n")
                } else {
                    format!("{path}({line}): Error: {message}\n\n{excerpt}\n")
                }
            }
            BlockStyle::FileError => format!("{path}: {level}: {message}\n"),
            BlockStyle::FileLine => format!("{path}: {level}: {message}"),
            BlockStyle::Pathless => format!("{level}: {message}\n"),
            BlockStyle::PathlessLine => format!("{level}: {message}"),
            BlockStyle::StylesheetParse => {
                if self.line.is_some() {
                    format!("{path}({line}): Error: {message}\n\n{excerpt}\n")
                } else {
                    format!("{path}: Error: {message}\n")
                }
            }
            BlockStyle::GeneratedCode => {
                format!("{path}\n\n{level}: {message}\n")
            }
            BlockStyle::LineMessage => format!("{line}: {message}"),
            BlockStyle::FilePositionedLine => {
                format!("{path}({line}): {level}: {message}")
            }
            BlockStyle::LowerWarning => format!("warning: {message}\n"),
            BlockStyle::LowerError => format!("error: {message}\n"),
        }
    }
}
