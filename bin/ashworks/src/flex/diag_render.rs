//! Modern diagnostics for the `ashworks` front end:
//! resolution of `--diagnostics-format` into a rendering
//! mode, conversion of pipeline records
//! (`ash_compiler::Diagnostic`) into `flex-cli-kit`
//! diagnostics with source text loaded from disk, and
//! emission helpers shared by the typed/facade compile
//! runners and the kit-tool subcommands.
//!
//! The compatibility pipelines keep producing legacy text
//! (their contract); this front end re-renders the parsed
//! records in pretty/short form. `json`/`sarif`/`text`
//! pass through untouched (the pipeline renders them, or
//! prints legacy text verbatim). Non-diagnostic stderr
//! lines (help suffixes, excerpt blocks) are replaced by
//! the snippet rendering in modern modes — the same
//! trade structured-diagnostics mode makes
//! (gaps);
//! when no record parses at all the captured text is
//! emitted verbatim instead of being dropped.

use std::collections::HashMap;

use crate::flex::args::Command;

use ash_cli_kit::report::{
    ByteSpan, Diagnostic as KitDiagnostic, ReportFormat, Severity as KitSeverity, SpanLabel,
    render_diagnostic,
};

/// How one invocation's diagnostics render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiagRender {
    /// The pipeline/tool renders as before (legacy text,
    /// or its own json/sarif document); bytes pass through.
    PassThrough,
    /// Re-render parsed records in this modern format.
    Modern(ReportFormat),
}

/// Resolved diagnostics mode for one `ashworks` invocation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModernDiag {
    pub(crate) render: DiagRender,
    pub(crate) color: bool,
    /// Whether the user named a format (or `--json`)
    /// explicitly; project-layer `ashworks.toml` values only
    /// apply when this is false.
    pub(crate) explicit: bool,
}

impl ModernDiag {
    /// Pass-through mode (pipeline renders).
    #[must_use]
    pub const fn passthrough(color: bool) -> Self {
        Self {
            render: DiagRender::PassThrough,
            color,
            explicit: true,
        }
    }

    /// Pipeline subcommands (`build`/`check`/`library`/…):
    /// `pretty`/`short` re-render here, `json`/`sarif`/
    /// `text` pass through, absent defaults to `Pretty`.
    #[must_use]
    pub fn pipeline(explicit: Option<&str>, json_shorthand: bool, color: bool) -> Self {
        match explicit {
            Some("pretty") => Self::modern(ReportFormat::Pretty, color),
            Some("short") => Self::modern(ReportFormat::Short, color),
            Some(_) => Self::passthrough(color),
            None if json_shorthand => Self::passthrough(color),
            None => Self {
                render: DiagRender::Modern(ReportFormat::Pretty),
                color,
                explicit: false,
            },
        }
    }

    const fn modern(format: ReportFormat, color: bool) -> Self {
        Self {
            render: DiagRender::Modern(format),
            color,
            explicit: true,
        }
    }

    /// Kit-tool subcommands: the format the tool's
    /// `Invocation` reporter renders in. The `--json`
    /// envelope modes keep legacy stderr (`JavaText`)
    /// unless an explicit format was named; `sarif` has
    /// no kit rendering and also stays `JavaText`.
    #[must_use]
    pub fn kit_format(explicit: Option<&str>, json_shorthand: bool) -> ReportFormat {
        match explicit {
            Some(value) => ReportFormat::parse(value).unwrap_or(ReportFormat::JavaText),
            None if json_shorthand => ReportFormat::JavaText,
            None => ReportFormat::Pretty,
        }
    }

    /// Kit-tool resolution as a `ModernDiag` (always a
    /// `Modern` render carrying the kit format).
    #[must_use]
    pub fn for_kit(explicit: Option<&str>, json_shorthand: bool, color: bool) -> Self {
        Self {
            render: DiagRender::Modern(Self::kit_format(explicit, json_shorthand)),
            color,
            explicit: explicit.is_some(),
        }
    }

    /// The `(format, color)` pair for `Invocation` reporters.
    #[must_use]
    pub const fn kit(self) -> (ReportFormat, bool) {
        match self.render {
            DiagRender::Modern(format) => (format, self.color),
            DiagRender::PassThrough => (ReportFormat::JavaText, self.color),
        }
    }

    /// Re-resolve against a project-file format value when
    /// the user did not name one on the command line.
    #[must_use]
    pub fn with_project_format(self, project_value: Option<&str>) -> Self {
        if self.explicit {
            return self;
        }
        match project_value {
            Some(value) => Self::pipeline(Some(value), false, self.color),
            None => self,
        }
    }
}

/// Load (and cache) a source file's text for span labels;
/// `None` for unreadable paths and pseudo-sources such as
/// `command line` (the record then renders short).
fn load_source(file: &str, cache: &mut HashMap<String, Option<String>>) -> Option<String> {
    cache
        .entry(file.to_string())
        .or_insert_with(|| std::fs::read_to_string(file).ok())
        .clone()
}

/// Label (and optional note) for the scanner's bare
/// `Syntax error.` record: the reference message carries no
/// detail, so the modern renderers name the offending text
/// under the caret instead. Other messages keep an empty label.
fn bare_syntax_error_hint(message: &str, source: &str, span: ByteSpan) -> (String, Option<String>) {
    if message.trim() != "Syntax error." {
        return (String::new(), None);
    }
    let Some(text) = source.get(span.start..span.end).filter(|t| !t.is_empty()) else {
        return (String::new(), None);
    };
    let shown: String = text.chars().take(24).collect();
    let note = text.contains('§').then(|| {
        "`§…§` and `§§…` are decompiler placeholders, not ActionScript; \
         the decompiler left this construct unconverted"
            .to_string()
    });
    (format!("unexpected `{shown}`"), note)
}

/// Convert one pipeline record into a kit diagnostic,
/// attaching the loaded source + byte span where the
/// record's position can be resolved against the file:
/// an explicit byte span wins, then the token at
/// `(line, column)`, then the whole line.
#[must_use]
pub fn to_kit_diagnostic(
    record: &ash_compiler::Diagnostic,
    cache: &mut HashMap<String, Option<String>>,
) -> KitDiagnostic {
    let severity = if matches!(record.severity, ash_compiler::Severity::Error) {
        KitSeverity::Error
    } else {
        KitSeverity::Warning
    };
    let mut diagnostic = match severity {
        KitSeverity::Error => KitDiagnostic::error(record.message.clone()),
        KitSeverity::Warning => KitDiagnostic::warning(record.message.clone()),
    };
    if let Some(code) = &record.code {
        diagnostic = diagnostic.with_code(code.clone());
    }
    if let Some(file) = &record.file {
        diagnostic = diagnostic.with_location(file.clone(), record.line, record.column);
        if let Some(source) = load_source(file, cache) {
            let span = match record.byte_span {
                Some((start, end)) => Some(ByteSpan::new(start, end)),
                None => match (record.line, record.column) {
                    (Some(line), Some(column)) => {
                        ByteSpan::token_at_line_col(&source, line, column)
                    }
                    (Some(line), None) => ByteSpan::line_span(&source, line),
                    (None, _) => None,
                },
            };
            if let Some(span) = span {
                let (label, note) = bare_syntax_error_hint(&record.message, &source, span);
                diagnostic = diagnostic.with_label(SpanLabel::primary(
                    Some(file.clone()),
                    Some(source),
                    span,
                    label,
                ));
                if let Some(note) = note {
                    diagnostic = diagnostic.with_note(note);
                }
            }
        }
    }
    diagnostic
}

/// Render parsed records in a modern format (one rendered
/// diagnostic + newline each, in order).
#[must_use]
pub fn render_records(
    records: &[ash_compiler::Diagnostic],
    format: ReportFormat,
    color: bool,
) -> String {
    let mut cache: HashMap<String, Option<String>> = HashMap::new();
    let mut out = String::new();
    for record in records {
        let diagnostic = to_kit_diagnostic(record, &mut cache);
        out.push_str(&render_diagnostic(&diagnostic, format, color));
        out.push('\n');
    }
    out
}

/// Emit captured pipeline stderr through the resolved
/// mode: modern modes render `records` (falling back to
/// the verbatim text when nothing parsed); pass-through
/// emits the text verbatim.
pub(crate) fn emit_stderr(
    records: &[ash_compiler::Diagnostic],
    fallback_text: &str,
    diag: ModernDiag,
    stderr: &mut dyn std::fmt::Write,
) {
    match diag.render {
        DiagRender::PassThrough => {
            let _ = write!(stderr, "{fallback_text}");
        }
        DiagRender::Modern(format) => {
            if records.is_empty() || fallback_text.is_empty() {
                // Nothing parsed (or nothing was written):
                // emit the captured text verbatim rather
                // than a fallback record over empty stderr.
                let _ = write!(stderr, "{fallback_text}");
            } else {
                let _ = write!(stderr, "{}", render_records(records, format, diag.color));
            }
        }
    }
}

/// Emit one spanless front-end warning (legacy shape, or
/// the modern short/pretty rendering).
pub(crate) fn write_simple_warning(
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
    message: &str,
) {
    match diag.render {
        DiagRender::Modern(format) => {
            let diagnostic = KitDiagnostic::warning(message);
            let _ = writeln!(
                stderr,
                "{}",
                render_diagnostic(&diagnostic, format, diag.color)
            );
        }
        DiagRender::PassThrough => {
            let _ = writeln!(stderr, "Warning: {message}");
        }
    }
}

/// Emit one spanless front-end error (`Error: <message>`
/// legacy shape, or the modern short/pretty rendering).
pub(crate) fn write_simple_error(
    stderr: &mut dyn std::fmt::Write,
    diag: ModernDiag,
    message: &str,
) {
    match diag.render {
        DiagRender::Modern(format) => {
            let diagnostic = KitDiagnostic::error(message);
            let _ = writeln!(
                stderr,
                "{}",
                render_diagnostic(&diagnostic, format, diag.color)
            );
        }
        DiagRender::PassThrough => {
            let _ = writeln!(stderr, "Error: {message}");
        }
    }
}

/// Resolve the diagnostics mode for one parsed invocation
///: pipeline subcommands re-render captured
/// records unless json/sarif/text was named; kit-tool
/// subcommands carry their format on the `Invocation`;
/// `doc`/`fmt`/`lint`/`debug` runners write their own
/// diagnostic text and keep it.
pub(crate) fn command_diag(command: &Command, color: bool) -> ModernDiag {
    match command {
        Command::Build(args) => ModernDiag::pipeline(
            args.common.diagnostics.diagnostics_format.as_deref(),
            args.common.remainder.json,
            color,
        ),
        Command::Check(args) => ModernDiag::pipeline(
            args.common.diagnostics.diagnostics_format.as_deref(),
            args.common.remainder.json,
            color,
        ),
        Command::DumpConfig(args) => ModernDiag::pipeline(
            args.common.diagnostics.diagnostics_format.as_deref(),
            args.common.remainder.json,
            color,
        ),
        Command::Library(args) => ModernDiag::pipeline(
            args.diagnostics.diagnostics_format.as_deref(),
            args.json,
            color,
        ),
        Command::Digest(args) => {
            ModernDiag::for_kit(args.diagnostics_format.as_deref(), args.json, color)
        }
        Command::Deps(args) => {
            ModernDiag::for_kit(args.diagnostics_format.as_deref(), args.json, color)
        }
        Command::Font(args) => {
            ModernDiag::for_kit(args.diagnostics_format.as_deref(), args.json, color)
        }
        Command::Locale(args) => {
            ModernDiag::for_kit(args.diagnostics_format.as_deref(), false, color)
        }
        Command::Asc(args) => {
            ModernDiag::for_kit(args.diagnostics_format.as_deref(), args.json, color)
        }
        Command::ConvertConfig(_)
        | Command::Doc(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Debug(_)
        | Command::Inspect(_)
        | Command::Verify(_)
        | Command::Completions(_) => ModernDiag::pipeline(None, false, color),
    }
}
