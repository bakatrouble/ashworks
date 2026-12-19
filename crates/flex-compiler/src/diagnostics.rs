//! Facade diagnostic types: semver-stable mirrors of the structured
//! records the CLIs render as text (`flex-compiler-core::structdiag`).
//!
//! Records are parsed from the captured stderr text with the same
//! header parser the structured-diagnostics modes use, then converted
//! field-for-field. `code` stays `None` on this path: by the time text
//! reaches the CLI writer the typed ASC codes have been flattened
//! away, and codes are never invented by matching message text (see
//! `docs/workflow/flex13-library-api.md`).

use flex_driver::structdiag::{DiagnosticRecord, Severity as RecordSeverity};

/// Diagnostic severity (`Error:` token vs `Warning:` token).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Severity {
    /// `Error:` — the token the reference exit-code rule counts.
    Error,
    /// `Warning:`.
    Warning,
}

impl Severity {
    /// Text token spelling (`"Error"` / `"Warning"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warning => "Warning",
        }
    }
}

impl From<RecordSeverity> for Severity {
    fn from(severity: RecordSeverity) -> Self {
        match severity {
            RecordSeverity::Error => Self::Error,
            RecordSeverity::Warning => Self::Warning,
        }
    }
}

/// One machine-readable diagnostic. Positions are `None` where the
/// rendered header carried none — never fabricated.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Source path as printed by the text renderer (pseudo-sources
    /// such as `command line` pass through verbatim), or `None` for
    /// bare `Error:`/`Warning:` lines.
    pub file: Option<String>,
    /// 1-based line, when the header carries `(line)`.
    pub line: Option<u32>,
    /// 1-based column, when the header carries `col: N`.
    pub column: Option<u32>,
    pub severity: Severity,
    /// Exact text-mode message (after the `Error:`/`Warning:` token).
    pub message: String,
    /// Stable rule id when the source type stamped one; on the
    /// text-parsed path always `None`, and for facade-validation
    /// failures the `flex-compiler.*` code (see `Diagnostics`).
    pub code: Option<String>,
    /// Byte-offset span `(start, end)` into `file`'s source,
    /// when the typed source carried one (FLEX-325; the
    /// text-parsed path leaves it `None` — line/column only).
    pub byte_span: Option<(usize, usize)>,
}

/// Parse captured pipeline stderr text into facade
/// diagnostics (the header grammar of
/// `docs/workflow/structured-diagnostics.md`). Used by the
/// modern `flex` front end to re-render compatibility-pipeline
/// output in pretty/short form (FLEX-325) on the paths where
/// no structured `Diagnostics` value is at hand.
#[must_use]
pub fn parse_text_diagnostics(text: &str) -> Vec<Diagnostic> {
    flex_driver::structdiag::parse_text_diagnostics(text)
        .iter()
        .map(Diagnostic::from)
        .collect()
}

impl From<&DiagnosticRecord> for Diagnostic {
    fn from(record: &DiagnosticRecord) -> Self {
        Self {
            file: record.file.clone(),
            line: record.line,
            column: record.column,
            severity: record.severity.into(),
            message: record.message.clone(),
            code: record.code.clone(),
            byte_span: record.byte_span,
        }
    }
}

/// Stable `code` for facade-validation failures (structural misuse of
/// [`crate::Project`], rejected before any compile runs).
pub const INVALID_PROJECT_CODE: &str = "flex-compiler.invalid-project";
/// Stable `code` when a pipeline-reported success produced no readable
/// output file at the expected path.
pub const OUTPUT_UNREADABLE_CODE: &str = "flex-compiler.output-unreadable";
/// Stable `code` for typed-request misuse (watch/version/help or a
/// front-end mode handed to [`crate::compile_typed`]), rejected
/// before any compile runs.
pub const INVALID_REQUEST_CODE: &str = "flex-compiler.invalid-request";

/// The error half of `compile(project) -> Result<output, Diagnostics>`.
///
/// Carries the parsed records plus the verbatim captured stdout/stderr
/// and the numeric exit code (the reference rule: exit == number of
/// `Error:` lines), so callers can render exactly what the CLI printed
/// or consume records machine-readably.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    records: Vec<Diagnostic>,
    exit_code: u8,
    stdout: String,
    stderr: String,
}

impl Diagnostics {
    /// Build from a captured pipeline run: records parsed from
    /// `stderr`; a failing run with no parseable record gains one
    /// fallback `Error` record carrying the first stderr line (the
    /// raw text is preserved regardless).
    #[must_use]
    pub(crate) fn from_capture(exit_code: u8, stdout: String, stderr: String) -> Self {
        let mut records: Vec<Diagnostic> = flex_driver::structdiag::parse_text_diagnostics(&stderr)
            .iter()
            .map(Diagnostic::from)
            .collect();
        if exit_code != 0 && records.is_empty() {
            let message = stderr
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("compilation failed")
                .to_string();
            records.push(Diagnostic {
                file: None,
                line: None,
                column: None,
                severity: Severity::Error,
                message,
                code: None,
                byte_span: None,
            });
        }
        Self {
            records,
            exit_code,
            stdout,
            stderr,
        }
    }

    /// Assemble from pre-parsed records (output-unreadable path).
    #[must_use]
    pub(crate) fn from_parts(
        records: Vec<Diagnostic>,
        exit_code: u8,
        stdout: String,
        stderr: String,
    ) -> Self {
        Self {
            records,
            exit_code,
            stdout,
            stderr,
        }
    }

    /// Typed-request misuse, rejected before any compile.
    #[must_use]
    pub(crate) fn invalid_request(message: &str) -> Self {
        Self::coded(message, INVALID_REQUEST_CODE)
    }

    /// One coded `Error` record, empty stdout (shared assembly).
    fn coded(message: &str, code: &str) -> Self {
        Self {
            records: vec![Diagnostic {
                file: None,
                line: None,
                column: None,
                severity: Severity::Error,
                message: message.to_string(),
                code: Some(code.to_string()),
                byte_span: None,
            }],
            exit_code: 1,
            stdout: String::new(),
            stderr: format!("Error: {message}\n"),
        }
    }

    /// Structural `Project` misuse, rejected before any compile.
    #[must_use]
    pub(crate) fn invalid_project(message: &str) -> Self {
        Self::coded(message, INVALID_PROJECT_CODE)
    }

    /// Parsed diagnostic records, in emission order.
    #[must_use]
    pub fn records(&self) -> &[Diagnostic] {
        &self.records
    }

    /// Numeric process exit code the CLI invocation produced.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        self.exit_code
    }

    /// Verbatim captured stdout (Loading lines, progress, banner).
    #[must_use]
    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    /// Verbatim captured stderr (the rendered CLI diagnostics).
    #[must_use]
    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    /// Whether any record is an `Error`.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.records
            .iter()
            .any(|record| record.severity == Severity::Error)
    }

    /// Number of `Error` records (the reference exit-code rule count).
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.severity == Severity::Error)
            .count()
    }

    /// Whether no records were captured at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Push one record (crate-internal assembly of composite failures).
    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        self.records.push(diagnostic);
    }
}

impl std::fmt::Display for Diagnostics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.stderr.is_empty() {
            return write!(f, "{}", self.stderr.trim_end_matches('\n'));
        }
        let messages: Vec<&str> = self
            .records
            .iter()
            .map(|record| record.message.as_str())
            .collect();
        write!(f, "{}", messages.join("\n"))
    }
}

impl std::error::Error for Diagnostics {}
