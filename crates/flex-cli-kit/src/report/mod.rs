//! Diagnostics rendering: tools feed structured
//! [`Diagnostic`] records (or the severity shortcuts) and
//! the [`Reporter`] renders them.
//!
//! Formats ([`ReportFormat`]):
//! - `JavaText` (default): the legacy Java console text
//!   (`Error: <msg>` / `Warning: <msg>` on stderr,
//!   byte-identical to the pre-kit tools). Legacy binaries
//!   keep this shape forever; nothing here changes it.
//! - `Pretty`: rustc-style source snippets (the modern
//!   `flex` CLI default, FLEX-325), rendered by
//!   `annotate-snippets` from the diagnostic's byte-offset
//!   labels; color only when the reporter was built with
//!   color enabled (terminal + no `NO_COLOR`, see
//!   [`resolve_color`]). Diagnostics without a usable
//!   labeled source fall back to `Short`.
//! - `Short`: one line per diagnostic,
//!   `<file>:<line>:<col>: <severity>[<code>]: <message>`
//!   (location/code segments omitted when unknown), notes
//!   on following `note:` lines.
//! - `Json`: one JSON object per diagnostic. Fields beyond
//!   `severity`/`message` appear only when the diagnostic
//!   carries them, so plain diagnostics render exactly as
//!   before this enum grew.
//!
//! Rendering never changes a tool's exit code.
//! `blank_line_after` is a `JavaText`-only shape (the JSON,
//! short and pretty renderers ignore it, as JSON always has).

pub mod pretty;
pub mod reporter;
pub mod span;

use std::fmt::Write as _;

pub use reporter::Reporter;
pub use span::{ByteSpan, SpanLabel};

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// `Error:` in Java-text format.
    Error,
    /// `Warning:` in Java-text format.
    Warning,
}

impl Severity {
    /// The format-stable machine name (`"error"`/`"warning"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// One structured diagnostic: severity + message, with the
/// legacy logger's trailing blank line as an explicit choice
/// (the Java console logger terminates `log` output with a
/// blank line on the paths the small tools use; other tools
/// print bare lines — the record says which shape applies),
/// plus the optional pretty-rendering payload (FLEX-325):
/// a stable `code`, `notes`, byte-offset `labels` with
/// sources, and a file/line/column `location` for records
/// that carry a position without source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Error or warning.
    pub severity: Severity,
    /// The message body (without the `Error: ` prefix).
    pub message: String,
    /// Emit the blank line after this diagnostic (the Java
    /// `ConsoleLogger.log` tail on the error paths;
    /// `JavaText` only).
    pub blank_line_after: bool,
    /// Stable rule id (`[E0321]` in pretty text), when the
    /// emitting type stamped one.
    pub code: Option<String>,
    /// Note lines rendered after the snippet (`note:` in
    /// short form).
    pub notes: Vec<String>,
    /// Labeled byte spans, in emission order.
    pub labels: Vec<SpanLabel>,
    /// Source path as printed, when known without a label.
    pub file: Option<String>,
    /// 1-based line, when known.
    pub line: Option<u32>,
    /// 1-based character column, when known.
    pub column: Option<u32>,
}

impl Diagnostic {
    fn bare(severity: Severity, message: impl Into<String>) -> Self {
        Self {
            severity,
            message: message.into(),
            blank_line_after: false,
            code: None,
            notes: Vec::new(),
            labels: Vec::new(),
            file: None,
            line: None,
            column: None,
        }
    }

    /// An error diagnostic (no trailing blank line).
    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self::bare(Severity::Error, message)
    }

    /// A warning diagnostic (no trailing blank line).
    #[must_use]
    pub fn warning(message: impl Into<String>) -> Self {
        Self::bare(Severity::Warning, message)
    }

    /// Add the legacy trailing blank line.
    #[must_use]
    pub fn with_blank_line(mut self) -> Self {
        self.blank_line_after = true;
        self
    }

    /// Attach the stable rule id.
    #[must_use]
    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Append one note.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Append notes.
    #[must_use]
    pub fn with_notes(mut self, notes: impl IntoIterator<Item = String>) -> Self {
        self.notes.extend(notes);
        self
    }

    /// Set the file/line/column location (position without
    /// source text; `Short` prints it, `Pretty` falls back
    /// to `Short` until a label carries the source).
    #[must_use]
    pub fn with_location(
        mut self,
        file: impl Into<String>,
        line: Option<u32>,
        column: Option<u32>,
    ) -> Self {
        self.file = Some(file.into());
        self.line = line.filter(|line| *line > 0);
        self.column = column.filter(|col| *col > 0);
        self
    }

    /// Append a labeled span.
    #[must_use]
    pub fn with_label(mut self, label: SpanLabel) -> Self {
        self.labels.push(label);
        self
    }

    /// Append the primary span over `source` (file may be
    /// `None` for anonymous text) with no label message.
    #[must_use]
    pub fn with_primary_span(
        mut self,
        file: Option<String>,
        source: String,
        span: ByteSpan,
    ) -> Self {
        self.labels
            .push(SpanLabel::primary(file, Some(source), span, ""));
        self
    }
}

/// How diagnostics are rendered to text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReportFormat {
    /// The legacy console text (`Error: ...` lines).
    #[default]
    JavaText,
    /// One `{"severity": ..., "message": ...}` JSON object
    /// per line on stderr (extra fields only when carried).
    Json,
    /// Rustc-style snippets (`error[CODE]: <msg>` + source
    /// excerpt + labeled carets + notes); spanless
    /// diagnostics fall back to [`Self::Short`].
    Pretty,
    /// One short line per diagnostic (see module docs).
    Short,
}

impl ReportFormat {
    /// Parse a `--diagnostics-format` value for the modern
    /// surface: `pretty` / `short` / `json`, plus `text` /
    /// `java` for the legacy shape. `None` for unknown
    /// values (including pipeline-only `sarif`, which the
    /// modern front end passes through untouched).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pretty" => Some(Self::Pretty),
            "short" => Some(Self::Short),
            "json" => Some(Self::Json),
            "text" | "java" => Some(Self::JavaText),
            _ => None,
        }
    }
}

/// Whether pretty output may carry ANSI color: a terminal
/// stderr without `NO_COLOR` set.
#[must_use]
pub const fn resolve_color(no_color: bool, stderr_is_tty: bool) -> bool {
    stderr_is_tty && !no_color
}

/// [`resolve_color`] against the process environment:
/// `NO_COLOR` present (any value, per the no-color.org
/// convention) disables; otherwise the real stderr's
/// terminal state decides.
#[must_use]
pub fn color_enabled_for_stderr() -> bool {
    resolve_color(
        std::env::var_os("NO_COLOR").is_some(),
        std::io::IsTerminal::is_terminal(&std::io::stderr()),
    )
}

/// The location one diagnostic prints in `Short` form and
/// in pretty headers: explicit file/line/column first,
/// else the primary label's file with line/column derived
/// from its byte span, else the primary label's file.
fn short_location(diagnostic: &Diagnostic) -> Option<String> {
    if let Some(file) = &diagnostic.file {
        return Some(match (diagnostic.line, diagnostic.column) {
            (Some(line), Some(col)) => format!("{file}:{line}:{col}"),
            (Some(line), None) => format!("{file}:{line}"),
            _ => file.clone(),
        });
    }
    let label = diagnostic
        .labels
        .iter()
        .find(|label| label.primary)
        .or_else(|| diagnostic.labels.first())?;
    let file = label.file.as_deref()?;
    if let Some(source) = &label.source
        && let Some((line, col)) = ByteSpan::line_col(source, label.span.start)
    {
        let line = label.line_start + line - 1;
        return Some(format!("{file}:{line}:{col}"));
    }
    Some(file.to_string())
}

/// `Short` rendering (no trailing newline): one line per
/// diagnostic, notes on their own `note:` lines.
#[must_use]
pub fn render_short(diagnostic: &Diagnostic) -> String {
    let mut out = String::new();
    let location = short_location(diagnostic);
    let mut header = String::new();
    if let Some(loc) = &location {
        header.push_str(loc);
        header.push_str(": ");
    }
    header.push_str(diagnostic.severity.as_str());
    if let Some(code) = &diagnostic.code {
        let _ = write!(header, "[{code}]");
    }
    header.push_str(": ");
    header.push_str(&diagnostic.message);
    out.push_str(&header);
    for note in &diagnostic.notes {
        out.push('\n');
        if let Some(loc) = &location {
            out.push_str(loc);
            out.push_str(": ");
        }
        out.push_str("note: ");
        out.push_str(note);
    }
    out
}

/// Render one diagnostic in `format` (pretty color per
/// `color`), without a trailing newline. This is the
/// reusable library entry point (FLEX-324's `flex-as2`
/// diagnostics render through it without a `Reporter`).
#[must_use]
pub fn render_diagnostic(diagnostic: &Diagnostic, format: ReportFormat, color: bool) -> String {
    match format {
        ReportFormat::JavaText => {
            let label = match diagnostic.severity {
                Severity::Error => "Error",
                Severity::Warning => "Warning",
            };
            let mut out = format!("{label}: {}", diagnostic.message);
            if diagnostic.blank_line_after {
                out.push('\n');
            }
            out
        }
        ReportFormat::Json => render_json(diagnostic),
        ReportFormat::Short => render_short(diagnostic),
        ReportFormat::Pretty => {
            pretty::render_pretty(diagnostic, color).unwrap_or_else(|| render_short(diagnostic))
        }
    }
}

fn render_json(diagnostic: &Diagnostic) -> String {
    let mut object = serde_json::Map::new();
    object.insert(
        "severity".to_string(),
        serde_json::Value::String(diagnostic.severity.as_str().to_string()),
    );
    object.insert(
        "message".to_string(),
        serde_json::Value::String(diagnostic.message.clone()),
    );
    if let Some(code) = &diagnostic.code {
        object.insert("code".to_string(), serde_json::Value::String(code.clone()));
    }
    if let Some(file) = &diagnostic.file {
        object.insert("file".to_string(), serde_json::Value::String(file.clone()));
    }
    if let Some(line) = diagnostic.line {
        object.insert("line".to_string(), serde_json::json!(line));
    }
    if let Some(column) = diagnostic.column {
        object.insert("column".to_string(), serde_json::json!(column));
    }
    if !diagnostic.notes.is_empty() {
        object.insert("notes".to_string(), serde_json::json!(diagnostic.notes));
    }
    if !diagnostic.labels.is_empty() {
        let labels: Vec<serde_json::Value> = diagnostic
            .labels
            .iter()
            .map(|label| {
                let mut entry = serde_json::Map::new();
                entry.insert("start".to_string(), serde_json::json!(label.span.start));
                entry.insert("end".to_string(), serde_json::json!(label.span.end));
                entry.insert(
                    "primary".to_string(),
                    serde_json::Value::Bool(label.primary),
                );
                if !label.message.is_empty() {
                    entry.insert(
                        "message".to_string(),
                        serde_json::Value::String(label.message.clone()),
                    );
                }
                if let Some(file) = &label.file {
                    entry.insert("file".to_string(), serde_json::Value::String(file.clone()));
                }
                serde_json::Value::Object(entry)
            })
            .collect();
        object.insert("labels".to_string(), serde_json::Value::Array(labels));
    }
    serde_json::Value::Object(object).to_string()
}
