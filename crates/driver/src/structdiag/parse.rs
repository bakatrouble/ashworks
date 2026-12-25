//! Text-header parser: captured stderr text → [`DiagnosticRecord`]s.
//!
//! The CLIs' typed diagnostics are flattened to reference text before
//! they reach the writer (e.g. `CompileError::ReportedDiagnostics`
//! bodies), so the structured collector parses the exact header grammar
//! those renderers emit — the `ConsoleLogger` shapes in
//! `adapters/report.rs` (`{path}: Error:`, `{path}({line}): Error:`,
//! `{path}({line}): col: {col} Error:`, the `: Warning:` colon variant,
//! bare `Error:`), `asc-frontend`'s `CheckDiagnostic` shapes
//! (`validate/mod.rs`), and the CLI's own `{source}: Error:` lines
//! (`flex-config` `CompatError::to_reference_line`, `command line: …`).
//!
//! Rules (syntactic only — message text is never inspected):
//! * A diagnostic starts at a line carrying the ` Error: ` /
//!   ` Warning: ` token (or starting `Error: ` / `Warning: `); the
//!   token is the severity — the same classification the exit-code
//!   rule counts (`Error:` lines) and `DiagKind` renders.
//! * The prefix before the token is parsed as `{path}`, `{path}({line})`,
//!   or `{path}({line}): col: {col}` (each with an optional trailing
//!   `:`); anything else is kept verbatim as the file (pseudo-sources
//!   like `command line` included). No prefix → no file.
//! * The message is the rest of the header line. Excerpt/caret lines
//!   of multi-line blocks carry no header token in the covered
//!   renderers and are skipped; a source line that itself matched the
//!   full header grammar would be misread; this is accepted.
//! * `code` is always `None` for text-parsed records: the typed codes
//!   (`AscCode`, `DiagKind`, adapter family ids) arrive on the typed
//!   [`ReportedRecord`] slice carried beside the text and overlay their
//!   parsed counterparts.
//!
//! Legacy fallback scope: this parser is only needed for direct CLI
//! usage/config lines, CLI link/output failures not carrying a typed
//! record, SWC library-load diagnostics, and `compc` library errors.
//! Adapter, analyzer, validation, warning and compiler-stage families
//! emit typed records directly ([`DiagnosticRecord::from_reported`]).

use ash_resolve::{ReportedRecord, ReportedSeverity};

use super::{DiagnosticRecord, Severity};

/// Parse every diagnostic header in captured stderr text, in order.
#[must_use]
pub fn parse_text_diagnostics(text: &str) -> Vec<DiagnosticRecord> {
    let mut records = Vec::new();
    for line in text.lines() {
        if let Some(record) = parse_header(line) {
            records.push(record);
        }
    }
    records
}

/// One header line → record, or `None` when the line is not a header.
fn parse_header(line: &str) -> Option<DiagnosticRecord> {
    let (severity, prefix, message) = split_severity(line)?;
    let (file, line_no, column) = parse_prefix(prefix);
    Some(DiagnosticRecord {
        file,
        line: line_no,
        column,
        severity,
        message: message.to_string(),
        code: None,
        target: None,
        // Text headers carry line/column only; a byte span
        // would have to be derived against the file's source
        // (the modern CLI's pretty path does that at render
        // time, from the record's line/column).
        byte_span: None,
    })
}

impl DiagnosticRecord {
    /// Typed record carried beside a driver failure text body: the
    /// source type's severity, code and byte span pass through.
    #[must_use]
    pub fn from_reported(record: &ReportedRecord) -> Self {
        let severity = match record.severity {
            ReportedSeverity::Error => Severity::Error,
            ReportedSeverity::Warning => Severity::Warning,
        };
        Self {
            file: record.file.clone(),
            line: record.line,
            column: record.column,
            severity,
            message: record.message.clone(),
            code: record.code.clone(),
            target: None,
            byte_span: record.byte_span,
        }
    }
}

/// Overlay typed records on text-parsed records (exact message +
/// severity match, in emission order); untyped records stay on the
/// text-parse fallback.
#[must_use]
pub fn merge_reported_records(
    parsed: &[DiagnosticRecord],
    typed: &[ReportedRecord],
) -> Vec<DiagnosticRecord> {
    let mut consumed = vec![false; typed.len()];
    let mut out: Vec<DiagnosticRecord> = Vec::with_capacity(parsed.len().max(typed.len()));
    for record in parsed {
        let matched = typed.iter().enumerate().position(|(index, candidate)| {
            !consumed[index]
                && candidate.message == record.message
                && matches!(
                    (candidate.severity, record.severity),
                    (ReportedSeverity::Error, Severity::Error)
                        | (ReportedSeverity::Warning, Severity::Warning)
                )
        });
        if let Some(index) = matched {
            consumed[index] = true;
            out.push(DiagnosticRecord::from_reported(&typed[index]));
        } else {
            out.push(record.clone());
        }
    }
    let unmatched: Vec<&ReportedRecord> = typed
        .iter()
        .zip(&consumed)
        .filter_map(|(record, used)| (!*used).then_some(record))
        .collect();
    if !unmatched.is_empty() && out.iter().all(|record| record.severity != Severity::Error) {
        out.extend(unmatched.into_iter().map(DiagnosticRecord::from_reported));
    }
    out
}

/// Split a header line into (severity, prefix before the level token,
/// message after it). Handles bare `Error: msg` lines and a trailing
/// `Error:` with an empty message.
fn split_severity(line: &str) -> Option<(Severity, &str, &str)> {
    for (token, severity) in [
        ("Error: ", Severity::Error),
        ("Warning: ", Severity::Warning),
    ] {
        if let Some(rest) = line.strip_prefix(token) {
            return Some((severity, "", rest));
        }
    }
    let mut best: Option<(usize, Severity, usize)> = None;
    for (token, severity) in [
        (" Error: ", Severity::Error),
        (" Warning: ", Severity::Warning),
    ] {
        if let Some(at) = line.find(token)
            && best.is_none_or(|(pos, _, _)| at < pos)
        {
            best = Some((at, severity, at + token.len()));
        }
    }
    if let Some((at, severity, msg_at)) = best {
        return Some((severity, &line[..at], &line[msg_at..]));
    }
    for (token, severity) in [
        (" Error:", Severity::Error),
        (" Warning:", Severity::Warning),
    ] {
        if let Some(prefix) = line.strip_suffix(token) {
            return Some((severity, prefix, ""));
        }
    }
    None
}

/// Parse the header prefix: `{path}`, `{path}({line})`, or
/// `{path}({line}): col: {col}` (optional trailing `:` on the whole
/// prefix, as in the colon-warning shape).
fn parse_prefix(prefix: &str) -> (Option<String>, Option<u32>, Option<u32>) {
    let trimmed = prefix.trim_end();
    let trimmed = trimmed.strip_suffix(':').unwrap_or(trimmed).trim_end();
    if trimmed.is_empty() {
        return (None, None, None);
    }
    // `{path}({line}): col: {col}` — column tail first.
    if let Some((head, col_text)) = trimmed.rsplit_once(": col: ")
        && let Ok(column) = col_text.trim().parse::<u32>()
        && column > 0
        && let Some((file, line)) = parse_positioned(head)
    {
        return (file, line, Some(column));
    }
    if let Some((file, line)) = parse_positioned(trimmed) {
        return (file, line, None);
    }
    (Some(trimmed.to_string()), None, None)
}

/// `{path}({digits})` at the very end of `head` → (path, line).
/// Line 0 maps to `None` (no renderer emits it positioned).
fn parse_positioned(head: &str) -> Option<(Option<String>, Option<u32>)> {
    let inner = head.strip_suffix(')')?;
    let open = inner.rfind('(')?;
    let digits = &inner[open + 1..];
    let line: u32 = digits.parse().ok()?;
    let path = &inner[..open];
    Some((
        (!path.is_empty()).then(|| path.to_string()),
        (line > 0).then_some(line),
    ))
}
