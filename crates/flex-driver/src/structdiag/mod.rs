//! Structured diagnostics (JSON / SARIF) shared by `mxmlc` and `compc`.
//!
//! The CLIs render diagnostics as reference text on the `stderr` writer
//! threaded through the whole pipeline (no `eprintln!` in either CLI).
//! That writer is the one collection point: in structured modes the
//! caller wraps it in [`CaptureWriter`], parses the captured text once
//! into [`DiagnosticRecord`]s ([`parse_text_diagnostics`]), and renders
//! both formats from those records ([`render`]). Text mode never wraps
//! the writer, so its bytes are untouched. See
//! `docs/workflow/structured-diagnostics.md` for schemas and gaps.
//!
//! Record collection is a seam for per-target documents (FLEX-5):
//! records carry an optional `target` tag and [`group_by_target`]
//! groups them in first-appearance order; renderers take a record
//! slice, so a later multi-target driver can render one document per
//! group without touching this module.

pub mod parse;
pub mod render;

pub use parse::parse_text_diagnostics;
pub use render::{render, render_json, render_sarif};

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// `Error:` — the token the reference exit-code rule counts
    /// (`cli/mod.rs`: exit == number of `Error:` lines).
    Error,
    /// `Warning:` — the `ConsoleLogger` warning token
    /// (`adapters/report.rs` `generic`/`warn_col` shapes).
    Warning,
}

impl Severity {
    /// JSON/SARIF spelling (`"error"` / `"warning"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// `--diagnostics-format` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagnosticsFormat {
    /// Reference text on stderr (default; byte-identical passthrough).
    #[default]
    Text,
    /// Versioned JSON envelope (`"schema": "flex-diagnostics/1"`).
    Json,
    /// SARIF 2.1.0 log.
    Sarif,
}

impl DiagnosticsFormat {
    /// Parse a flag value; unknown/absent falls back to [`Self::Text`]
    /// (the CLIs restrict values with clap possible-values, so this is
    /// only a defensive default).
    #[must_use]
    pub fn from_flag(value: Option<&str>) -> Self {
        match value {
            Some("json") => Self::Json,
            Some("sarif") => Self::Sarif,
            _ => Self::Text,
        }
    }

    /// Whether stderr is captured and rendered structured instead of
    /// passed through as text.
    #[must_use]
    pub const fn is_structured(self) -> bool {
        !matches!(self, Self::Text)
    }
}

/// One machine-readable diagnostic. Fields are exactly what the source
/// type carried: positions are `None` where the text header (or the
/// typed source) has none — never fabricated — and `code` is `None`
/// unless the source type stamped one (see the `from_*` conversions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticRecord {
    /// Source path as printed by the text renderer (pseudo-sources
    /// such as `command line` pass through verbatim), or `None` for
    /// bare `Error:`/`Warning:` lines.
    pub file: Option<String>,
    /// 1-based line, when the header carries `(line)`.
    pub line: Option<u32>,
    /// 1-based column, when the header carries `col: N`.
    pub column: Option<u32>,
    /// From the `Error:`/`Warning:` header token (or the typed
    /// source's severity, for the `from_*` conversions).
    pub severity: Severity,
    /// Exact text-mode message (the part after `Error: ` on the
    /// header line; excerpt/caret lines are not part of it).
    pub message: String,
    /// Stable rule id when the source type has one (currently only
    /// ASC diagnostics via [`Self::from_asc_diagnostic`]); `None`
    /// otherwise — per-message codes are never invented by matching
    /// message text.
    pub code: Option<String>,
    /// Owning compile target when known (FLEX-5 seam); the current
    /// single-target drivers leave this `None`.
    pub target: Option<String>,
    /// Byte-offset span `(start, end)` into the source file,
    /// when the typed source carried one (FLEX-325 pretty
    /// threading): `asc-frontend` resolution diagnostics carry
    /// their full `Span { offset, len }`; text-parsed records
    /// and line/column-only sources (MXML validation, semantic
    /// checks) leave it `None` — a span is never derived from
    /// message text. Not emitted in JSON/SARIF (the
    /// `flex-diagnostics/1` schema is unchanged); pretty
    /// renderers consume it with the file's source text.
    pub byte_span: Option<(usize, usize)>,
}

impl DiagnosticRecord {
    /// Unpositioned record with no code/target.
    #[must_use]
    pub fn new(severity: Severity, message: impl Into<String>) -> Self {
        Self {
            file: None,
            line: None,
            column: None,
            severity,
            message: message.into(),
            code: None,
            target: None,
            byte_span: None,
        }
    }

    /// Attach the stable rule id the source type stamped, if any.
    #[must_use]
    pub fn with_code(mut self, code: Option<String>) -> Self {
        self.code = code;
        self
    }

    /// Tag the record with its compile target (FLEX-5 seam).
    #[must_use]
    pub fn with_target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// From a `flex-mxml` validation diagnostic
    /// (`flex_mxml::gen::ValidationError { line, message }`): always an
    /// error (the renderer emits `Error:` for every entry,
    /// `adapters/mxml_model.rs::render_validation_errors`); line 0 is
    /// the file-level shape, so it maps to no line. The type carries
    /// no code, so `code` stays `None`.
    #[must_use]
    pub fn from_validation_error(file: &str, error: &flex_mxml::r#gen::ValidationError) -> Self {
        Self {
            file: Some(file.to_string()),
            line: (error.line > 0).then_some(error.line),
            column: None,
            severity: Severity::Error,
            message: error.message.clone(),
            code: None,
            target: None,
            // `ValidationError` carries a line only; no byte
            // offset exists to thread.
            byte_span: None,
        }
    }

    /// From an `asc-frontend` semantic check diagnostic
    /// (`CheckDiagnostic`): severity is the typed [`DiagKind`] mapping
    /// the text renderer uses (`validate/mod.rs`: `Error`/`FileError`
    /// render `Error:`, the warning kinds render `Warning:`); the
    /// `FileError` shape carries no position. The type carries no
    /// code, so `code` stays `None`.
    #[must_use]
    pub fn from_check_diagnostic(
        diagnostic: &asc_frontend::semantics::validate::CheckDiagnostic,
    ) -> Self {
        use asc_frontend::semantics::validate::DiagKind;
        let (severity, positioned) = match diagnostic.kind {
            DiagKind::Error => (Severity::Error, true),
            DiagKind::FileError => (Severity::Error, false),
            DiagKind::LintWarning | DiagKind::ColonWarning => (Severity::Warning, true),
        };
        Self {
            file: (!diagnostic.path.is_empty()).then(|| diagnostic.path.clone()),
            line: positioned
                .then_some(diagnostic.line)
                .filter(|line| *line > 0),
            column: positioned.then_some(diagnostic.col).filter(|col| *col > 0),
            severity,
            message: diagnostic.body.clone(),
            code: None,
            target: None,
            // `CheckDiagnostic` carries line/column (and an
            // excerpt) but no byte offset; deriving one here
            // would need the full source the caller may not
            // have paired with the diagnostic.
            byte_span: None,
        }
    }

    /// From an `asc-frontend` resolution diagnostic
    /// (`semantics::Diagnostic`): severity and ASC code are the typed
    /// fields stamped at emission (`symbols.rs`); the rule id is the
    /// `AscCode` variant name, `None` for [`asc_frontend::AscCode::Uncoded`].
    /// Span line/column 0 (no span recorded) map to `None`.
    #[must_use]
    pub fn from_asc_diagnostic(diagnostic: &asc_frontend::semantics::Diagnostic) -> Self {
        let severity = match diagnostic.severity {
            asc_frontend::semantics::Severity::Error => Severity::Error,
            asc_frontend::semantics::Severity::Warning => Severity::Warning,
        };
        let code = if diagnostic.code == asc_frontend::AscCode::Uncoded {
            None
        } else {
            Some(format!("{:?}", diagnostic.code))
        };
        Self {
            file: (!diagnostic.path.is_empty()).then(|| diagnostic.path.clone()),
            line: (diagnostic.span.line > 0).then_some(diagnostic.span.line),
            column: (diagnostic.span.column > 0).then_some(diagnostic.span.column),
            severity,
            message: diagnostic.message.clone(),
            code,
            target: None,
            // The typed span is already in byte offsets
            // (`asc_parser::lexer::Span`): thread it verbatim.
            byte_span: (diagnostic.span.line > 0)
                .then_some((diagnostic.span.offset, diagnostic.span.end())),
        }
    }

    /// From an `asc-parser` parse error
    /// (`asc_frontend::parser::ParseError`): the parser's
    /// token-index error spans are converted to byte offsets
    /// at `to_parse_error` (`chumsky/error.rs`), so the error
    /// carries a byte `offset` but no length — the byte span
    /// is the point there, and pretty renderers widen it to
    /// the token at the offset. The ASC code maps like
    /// [`Self::from_asc_diagnostic`]'s.
    #[must_use]
    pub fn from_parse_error(file: &str, error: &asc_frontend::parser::ParseError) -> Self {
        let code = if error.code == asc_frontend::AscCode::Uncoded {
            None
        } else {
            Some(format!("{:?}", error.code))
        };
        Self {
            file: (!file.is_empty()).then(|| file.to_string()),
            line: (error.line > 0).then_some(error.line),
            column: (error.column > 0).then_some(error.column),
            severity: Severity::Error,
            message: error.message.clone(),
            code,
            target: None,
            byte_span: Some((error.offset, error.offset)),
        }
    }
}

/// Group records by their `target` tag in first-appearance order
/// (untagged records form the `None` group). FLEX-5 seam: a
/// multi-target driver can render one document per group.
#[must_use]
pub fn group_by_target<'a>(
    records: &'a [DiagnosticRecord],
) -> Vec<(Option<&'a str>, Vec<&'a DiagnosticRecord>)> {
    let mut groups: Vec<(Option<&'a str>, Vec<&'a DiagnosticRecord>)> = Vec::new();
    for record in records {
        let key = record.target.as_deref();
        if let Some((_, members)) = groups.iter_mut().find(|(k, _)| *k == key) {
            members.push(record);
        } else {
            groups.push((key, vec![record]));
        }
    }
    groups
}

/// `fmt::Write` wrapper that captures everything written to it (the
/// CLI stderr writer) so the caller can parse it into records after
/// the run. With `tee`, bytes also pass through to the inner writer
/// (text mode stays live); the CLIs use capture-only in structured
/// modes and do not wrap at all in text mode.
pub struct CaptureWriter<'a> {
    inner: &'a mut dyn std::fmt::Write,
    captured: String,
    tee: bool,
}

impl<'a> CaptureWriter<'a> {
    /// Wrap `inner`; `tee` controls pass-through to `inner`.
    #[must_use]
    pub fn new(inner: &'a mut dyn std::fmt::Write, tee: bool) -> Self {
        Self {
            inner,
            captured: String::new(),
            tee,
        }
    }

    /// Everything captured so far.
    #[must_use]
    pub fn captured(&self) -> &str {
        &self.captured
    }
}

impl std::fmt::Write for CaptureWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let _ = self.captured.write_str(s);
        if self.tee {
            self.inner.write_str(s)?;
        }
        Ok(())
    }
}

/// Run `body` with `stderr`, capturing its output first when
/// `format` is structured. Returns the body's exit code (unchanged)
/// plus the captured text (`None` in text mode, where nothing is
/// wrapped and the writer passes through untouched).
pub fn run_maybe_captured<F>(
    format: DiagnosticsFormat,
    stderr: &mut dyn std::fmt::Write,
    body: F,
) -> (std::process::ExitCode, Option<String>)
where
    F: FnOnce(&mut dyn std::fmt::Write) -> std::process::ExitCode,
{
    if format.is_structured() {
        let mut capture = CaptureWriter::new(stderr, false);
        let code = body(&mut capture);
        (code, Some(capture.captured().to_string()))
    } else {
        (body(stderr), None)
    }
}

/// [`run_maybe_captured`] + [`emit_structured`] in one call: run
/// `body`, render its captured diagnostics (structured modes only),
/// and return the body's exit code unchanged.
pub fn run_structured<F>(
    format: DiagnosticsFormat,
    tool_name: &str,
    tool_version: &str,
    output: Option<&std::path::Path>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    body: F,
) -> std::process::ExitCode
where
    F: FnOnce(&mut dyn std::fmt::Write, &mut dyn std::fmt::Write) -> std::process::ExitCode,
{
    let (code, captured) = run_maybe_captured(format, stderr, |err| body(stdout, err));
    if let Some(text) = &captured {
        emit_structured(
            format,
            tool_name,
            tool_version,
            text,
            output,
            stdout,
            stderr,
        );
    }
    code
}

/// Render captured stderr text as a structured document to `output`
/// (or stdout). A failed file write reports on `stderr` and loses
/// the document; the compile exit code is the caller's to keep.
pub fn emit_structured(
    format: DiagnosticsFormat,
    tool_name: &str,
    tool_version: &str,
    captured: &str,
    output: Option<&std::path::Path>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) {
    let records = parse_text_diagnostics(captured);
    let Some(document) = render(&records, format, tool_name, tool_version) else {
        return;
    };
    if let Some(path) = output {
        if let Err(error) = std::fs::write(path, &document) {
            let _ = writeln!(
                stderr,
                "Error: cannot write diagnostics to '{}': {error}",
                path.display()
            );
        }
    } else {
        let _ = write!(stdout, "{document}");
    }
}
