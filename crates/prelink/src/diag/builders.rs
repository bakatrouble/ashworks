//! `DiagnosticBlock` constructors (one per reference text shape) and
//! block joining.

use ash_resolve::{ReportedCode, ReportedRecord, ReportedSeverity};

use super::{BlockStyle, DiagnosticBlock};
use crate::report::excerpt_line;

impl DiagnosticBlock {
    #[expect(
        clippy::too_many_arguments,
        reason = "one internal constructor mirroring the record plus legacy shape fields"
    )]
    fn base(
        style: BlockStyle,
        path: Option<&str>,
        line: Option<u32>,
        printed_line: i32,
        column: Option<u32>,
        severity: ReportedSeverity,
        message: impl Into<String>,
        excerpt: Option<String>,
    ) -> Self {
        let message = message.into();
        let record = ReportedRecord {
            file: path.map(str::to_string),
            line: line.filter(|line| *line > 0),
            column: column.filter(|column| *column > 0),
            severity,
            message,
            code: Some(ReportedCode::Diagnostic.as_str().to_string()),
            found: None,
            label: None,
            byte_span: None,
        };
        Self {
            record,
            style,
            line: Some(printed_line),
            excerpt,
            header_path: None,
            prefix: None,
        }
    }

    #[must_use]
    pub fn asc_block(
        path: &str,
        line: u32,
        col: u32,
        message: impl Into<String>,
        excerpt: &str,
    ) -> Self {
        Self::base(
            BlockStyle::AscBlock,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            Some(col),
            ReportedSeverity::Error,
            message,
            Some(excerpt.to_string()),
        )
    }

    #[must_use]
    pub fn warn_col(
        path: &str,
        line: u32,
        col: u32,
        message: impl Into<String>,
        excerpt: &str,
    ) -> Self {
        Self::base(
            BlockStyle::WarnCol,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            Some(col),
            ReportedSeverity::Warning,
            message,
            Some(excerpt.to_string()),
        )
    }

    #[must_use]
    pub fn warn_col_colon(
        path: &str,
        line: u32,
        col: u32,
        message: impl Into<String>,
        excerpt: &str,
    ) -> Self {
        Self::base(
            BlockStyle::WarnColColon,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            Some(col),
            ReportedSeverity::Warning,
            message,
            Some(excerpt.to_string()),
        )
    }

    #[must_use]
    pub fn error_line(path: &str, line: i32, message: impl Into<String>, lines: &[&str]) -> Self {
        let u_line = u32::try_from(line).ok();
        Self::base(
            BlockStyle::ErrorLine,
            Some(path),
            u_line,
            line,
            None,
            ReportedSeverity::Error,
            message,
            Some(excerpt_line(lines, line).to_string()),
        )
    }

    #[must_use]
    pub fn generic(
        path: &str,
        line: i32,
        warning: bool,
        message: impl Into<String>,
        lines: &[&str],
    ) -> Self {
        let u_line = u32::try_from(line).ok();
        Self::base(
            BlockStyle::Generic,
            Some(path),
            u_line,
            line,
            None,
            if warning {
                ReportedSeverity::Warning
            } else {
                ReportedSeverity::Error
            },
            message,
            Some(excerpt_line(lines, line).to_string()),
        )
    }

    #[must_use]
    pub fn generic_excerpt(
        path: &str,
        line: u32,
        warning: bool,
        message: impl Into<String>,
        excerpt: &str,
    ) -> Self {
        Self::base(
            BlockStyle::Generic,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            None,
            if warning {
                ReportedSeverity::Warning
            } else {
                ReportedSeverity::Error
            },
            message,
            Some(excerpt.to_string()),
        )
    }

    #[must_use]
    pub fn embed_block(
        path: &str,
        line: u32,
        col: Option<u32>,
        message: impl Into<String>,
        excerpt: &str,
    ) -> Self {
        Self::base(
            BlockStyle::EmbedBlock,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            col,
            ReportedSeverity::Error,
            message,
            Some(excerpt.to_string()),
        )
    }

    #[must_use]
    pub fn file_error(path: &str, message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::FileError,
            Some(path),
            None,
            0,
            None,
            ReportedSeverity::Error,
            message,
            None,
        )
    }

    #[must_use]
    pub fn file_line(path: &str, severity: ReportedSeverity, message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::FileLine,
            Some(path),
            None,
            0,
            None,
            severity,
            message,
            None,
        )
    }

    #[must_use]
    pub fn file_error_with(
        path: &str,
        severity: ReportedSeverity,
        message: impl Into<String>,
    ) -> Self {
        Self::base(
            BlockStyle::FileError,
            Some(path),
            None,
            0,
            None,
            severity,
            message,
            None,
        )
    }

    #[must_use]
    pub fn pathless_error(message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::Pathless,
            None,
            None,
            0,
            None,
            ReportedSeverity::Error,
            message,
            None,
        )
    }

    #[must_use]
    pub fn pathless_line(severity: ReportedSeverity, message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::PathlessLine,
            None,
            None,
            0,
            None,
            severity,
            message,
            None,
        )
    }

    #[must_use]
    pub fn pathless_warning(message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::Pathless,
            None,
            None,
            0,
            None,
            ReportedSeverity::Warning,
            message,
            None,
        )
    }

    #[must_use]
    pub fn generated_code(path: &str, message: impl Into<String>) -> Self {
        let mut block = Self::base(
            BlockStyle::GeneratedCode,
            None,
            None,
            0,
            None,
            ReportedSeverity::Error,
            message,
            None,
        );
        block.header_path = Some(path.to_string());
        block
    }

    /// Bare `{line}: {message}` warning line (CSS parse warnings in
    /// unit diagnostics; the record still carries the file path).
    #[must_use]
    pub fn line_message(path: &str, line: u32, message: impl Into<String>) -> Self {
        Self::base(
            BlockStyle::LineMessage,
            Some(path),
            Some(line),
            i32::try_from(line).unwrap_or(i32::MAX),
            None,
            ReportedSeverity::Warning,
            message,
            None,
        )
    }

    #[must_use]
    pub fn stylesheet_parse_error(path: &str, style_line: Option<(i32, &str)>) -> Self {
        let message = format!("Error parsing stylesheet: {path}");
        if let Some((line, excerpt)) = style_line {
            let u_line = u32::try_from(line).ok();
            Self::base(
                BlockStyle::StylesheetParse,
                Some(path),
                u_line,
                line,
                None,
                ReportedSeverity::Error,
                message,
                Some(excerpt.to_string()),
            )
        } else {
            let mut block = Self::base(
                BlockStyle::StylesheetParse,
                Some(path),
                None,
                0,
                None,
                ReportedSeverity::Error,
                message,
                None,
            );
            block.line = None;
            block
        }
    }
}

/// Render a slice of blocks the way consecutive `printError` calls
/// land on stderr, returning both the text and the typed records.
#[must_use]
pub fn join_blocks(blocks: &[DiagnosticBlock]) -> (String, Vec<ReportedRecord>) {
    let rendered: Vec<String> = blocks.iter().map(DiagnosticBlock::render).collect();
    let mut body = rendered.join("\n");
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    let records = blocks.iter().map(|b| b.record.clone()).collect();
    (body, records)
}

/// Render only the legacy text of a slice of blocks.
#[must_use]
pub fn render_blocks(blocks: &[DiagnosticBlock]) -> String {
    join_blocks(blocks).0
}

/// Push blocks onto a unit's diagnostics in order (text plus record).
pub fn push_blocks(
    diags: &mut ash_resolve::Diags,
    blocks: impl IntoIterator<Item = DiagnosticBlock>,
) {
    for block in blocks {
        diags.push_diag(block.into_unit_diag());
    }
}
