//! Diagnostics rendering: tools feed structured
//! [`Diagnostic`] records (or the severity shortcuts) and
//! the [`Reporter`] renders them. The default format is the
//! legacy Java console text (`Error: <msg>` /
//! `Warning: <msg>` on stderr, byte-identical to the
//! pre-kit tools); [`ReportFormat::Json`] emits one JSON
//! object per diagnostic for machine consumers. Rendering
//! never changes a tool's exit code.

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
/// print bare lines — the record says which shape applies).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Error or warning.
    pub severity: Severity,
    /// The message body (without the `Error: ` prefix).
    pub message: String,
    /// Emit the blank line after this diagnostic (the Java
    /// `ConsoleLogger.log` tail on the error paths).
    pub blank_line_after: bool,
}

impl Diagnostic {
    /// An error diagnostic (no trailing blank line).
    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            blank_line_after: false,
        }
    }

    /// A warning diagnostic (no trailing blank line).
    #[must_use]
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
            blank_line_after: false,
        }
    }

    /// Add the legacy trailing blank line.
    #[must_use]
    pub fn with_blank_line(mut self) -> Self {
        self.blank_line_after = true;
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
    /// per line on stderr.
    Json,
}

/// Renders diagnostics to an invocation's streams.
pub struct Reporter<'a> {
    stdout: &'a mut dyn std::io::Write,
    stderr: &'a mut dyn std::io::Write,
    format: ReportFormat,
}

impl<'a> Reporter<'a> {
    /// A reporter in the legacy Java-text format.
    pub fn new(stdout: &'a mut dyn std::io::Write, stderr: &'a mut dyn std::io::Write) -> Self {
        Self {
            stdout,
            stderr,
            format: ReportFormat::default(),
        }
    }

    /// A reporter in an explicit format.
    #[must_use]
    pub fn with_format(
        stdout: &'a mut dyn std::io::Write,
        stderr: &'a mut dyn std::io::Write,
        format: ReportFormat,
    ) -> Self {
        Self {
            stdout,
            stderr,
            format,
        }
    }

    /// The active format.
    #[must_use]
    pub const fn report_format(&self) -> ReportFormat {
        self.format
    }

    /// Set the active format.
    pub fn set_format(&mut self, format: ReportFormat) {
        self.format = format;
    }

    /// Raw stdout access (banners, progress, tool output
    /// that is not a diagnostic).
    pub fn stdout(&mut self) -> &mut dyn std::io::Write {
        self.stdout
    }

    /// Raw stderr access (non-diagnostic stderr text).
    pub fn stderr(&mut self) -> &mut dyn std::io::Write {
        self.stderr
    }

    /// Split into the two raw streams in one borrow, for
    /// callees that take `(&mut dyn Write, &mut dyn Write)`
    /// pairs (the legacy two-stream tool seams).
    pub fn split(&mut self) -> (&mut dyn std::io::Write, &mut dyn std::io::Write) {
        (self.stdout, self.stderr)
    }

    /// One plain line on stdout (informational tool output).
    pub fn info(&mut self, message: &str) {
        let _ = writeln!(self.stdout, "{message}");
    }

    /// Render one structured diagnostic in the active format.
    pub fn diagnostic(&mut self, diagnostic: &Diagnostic) {
        match self.format {
            ReportFormat::JavaText => {
                let label = match diagnostic.severity {
                    Severity::Error => "Error",
                    Severity::Warning => "Warning",
                };
                let _ = writeln!(self.stderr, "{label}: {}", diagnostic.message);
                if diagnostic.blank_line_after {
                    let _ = writeln!(self.stderr);
                }
            }
            ReportFormat::Json => {
                let line = serde_json::json!({
                    "severity": diagnostic.severity.as_str(),
                    "message": diagnostic.message,
                });
                let _ = writeln!(self.stderr, "{line}");
            }
        }
    }

    /// `Error: <message>` on stderr (no trailing blank line).
    pub fn error(&mut self, message: &str) {
        self.diagnostic(&Diagnostic::error(message));
    }

    /// `Error: <message>` plus the legacy blank line.
    pub fn error_blank(&mut self, message: &str) {
        self.diagnostic(&Diagnostic::error(message).with_blank_line());
    }

    /// `Warning: <message>` on stderr (no trailing blank line).
    pub fn warning(&mut self, message: &str) {
        self.diagnostic(&Diagnostic::warning(message));
    }

    /// `Warning: <message>` plus the legacy blank line.
    pub fn warning_blank(&mut self, message: &str) {
        self.diagnostic(&Diagnostic::warning(message).with_blank_line());
    }
}
