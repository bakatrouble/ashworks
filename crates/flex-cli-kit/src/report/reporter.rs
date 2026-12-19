//! [`Reporter`]: renders structured diagnostics to an
//! invocation's streams in the active [`ReportFormat`].

use super::{Diagnostic, ReportFormat, render_diagnostic};

/// Renders diagnostics to an invocation's streams.
pub struct Reporter<'a> {
    stdout: &'a mut dyn std::io::Write,
    stderr: &'a mut dyn std::io::Write,
    format: ReportFormat,
    color: bool,
}

impl<'a> Reporter<'a> {
    /// A reporter in the legacy Java-text format.
    pub fn new(stdout: &'a mut dyn std::io::Write, stderr: &'a mut dyn std::io::Write) -> Self {
        Self {
            stdout,
            stderr,
            format: ReportFormat::default(),
            color: false,
        }
    }

    /// A reporter in an explicit format (no color).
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
            color: false,
        }
    }

    /// A reporter in an explicit format with color control
    /// (only `Pretty` honors it; styled vs plain renderer).
    #[must_use]
    pub fn with_format_and_color(
        stdout: &'a mut dyn std::io::Write,
        stderr: &'a mut dyn std::io::Write,
        format: ReportFormat,
        color: bool,
    ) -> Self {
        Self {
            stdout,
            stderr,
            format,
            color,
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

    /// Whether pretty rendering may emit ANSI color.
    #[must_use]
    pub const fn color_enabled(&self) -> bool {
        self.color
    }

    /// Set the pretty color switch.
    pub fn set_color(&mut self, color: bool) {
        self.color = color;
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
        let text = render_diagnostic(diagnostic, self.format, self.color);
        let _ = writeln!(self.stderr, "{text}");
        // JavaText's trailing blank line rides inside
        // `text` (see `render_diagnostic`); the newline
        // above terminates the last line, the embedded one
        // adds the blank.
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
