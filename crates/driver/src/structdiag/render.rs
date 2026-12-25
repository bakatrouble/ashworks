//! [`DiagnosticRecord`] → JSON / SARIF rendering.
//!
//! JSON schema `flex-diagnostics/1`: an envelope object
//! `{schema, tool:{name,version}, diagnostics:[record…]}` where each
//! record is `{severity, message, file, line, column, code, target}`
//! with `null` for absent fields. Both renderers are pure
//! functions of the record slice (the per-target seam: render
//! one slice per target group).

use std::fmt::Write as _;

use super::parse::{merge_reported_records, parse_text_diagnostics};
use super::{DiagnosticRecord, DiagnosticsFormat, Severity};
use ash_resolve::ReportedRecord;

/// Render `records` in `format`. Returns `None` for
/// [`DiagnosticsFormat::Text`]: text mode is a byte-identical
/// pass-through of the captured writer, never a re-render.
#[must_use]
pub fn render(
    records: &[DiagnosticRecord],
    format: DiagnosticsFormat,
    tool_name: &str,
    tool_version: &str,
) -> Option<String> {
    match format {
        DiagnosticsFormat::Text => None,
        DiagnosticsFormat::Json => Some(render_json(records, tool_name, tool_version)),
        DiagnosticsFormat::Sarif => Some(render_sarif(records, tool_name, tool_version)),
    }
}

/// JSON escape (quotes, backslash, named controls, `\u00XX` below
/// 0x20); all other characters pass through as UTF-8.
fn escape_json(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(ch));
            }
            ch => out.push(ch),
        }
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    escape_json(text, &mut out);
    out.push('"');
    out
}

fn opt_string(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_string(), quoted)
}

fn opt_number(value: Option<u32>) -> String {
    value.map_or_else(|| "null".to_string(), |n| n.to_string())
}

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

/// Render the versioned JSON envelope (`flex-diagnostics/1`).
#[must_use]
pub fn render_json(records: &[DiagnosticRecord], tool_name: &str, tool_version: &str) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"schema\": \"flex-diagnostics/1\",\n");
    out.push_str("  \"tool\": {\n");
    let _ = writeln!(out, "    \"name\": {},", quoted(tool_name));
    let _ = writeln!(out, "    \"version\": {}", quoted(tool_version));
    out.push_str("  },\n");
    if records.is_empty() {
        out.push_str("  \"diagnostics\": []\n");
    } else {
        out.push_str("  \"diagnostics\": [\n");
        for (index, record) in records.iter().enumerate() {
            out.push_str("    {\n");
            let _ = writeln!(
                out,
                "      \"severity\": {},",
                quoted(level(record.severity))
            );
            let _ = writeln!(out, "      \"message\": {},", quoted(&record.message));
            let _ = writeln!(
                out,
                "      \"file\": {},",
                opt_string(record.file.as_deref())
            );
            let _ = writeln!(out, "      \"line\": {},", opt_number(record.line));
            let _ = writeln!(out, "      \"column\": {},", opt_number(record.column));
            let _ = writeln!(
                out,
                "      \"code\": {},",
                opt_string(record.code.as_deref())
            );
            let _ = writeln!(
                out,
                "      \"target\": {}",
                opt_string(record.target.as_deref())
            );
            out.push_str(if index + 1 == records.len() {
                "    }\n"
            } else {
                "    },\n"
            });
        }
        out.push_str("  ]\n");
    }
    out.push_str("}\n");
    out
}

/// Render a SARIF 2.1.0 log with a single run. `ruleId` is emitted
/// only for records carrying a `code`; locations appear only when a
/// file is known, with `region.startLine`/`startColumn` only when the
/// record has them.
#[must_use]
pub fn render_sarif(records: &[DiagnosticRecord], tool_name: &str, tool_version: &str) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\",\n");
    out.push_str("  \"version\": \"2.1.0\",\n");
    out.push_str("  \"runs\": [\n");
    out.push_str("    {\n");
    out.push_str("      \"tool\": {\n");
    out.push_str("        \"driver\": {\n");
    let _ = writeln!(out, "          \"name\": {},", quoted(tool_name));
    let rules = rule_ids(records);
    let version_comma = if rules.is_empty() { "" } else { "," };
    let _ = writeln!(
        out,
        "          \"version\": {}{version_comma}",
        quoted(tool_version)
    );
    if rules.is_empty() {
        out.push_str("        }\n");
    } else {
        out.push_str("          \"rules\": [\n");
        for (index, id) in rules.iter().enumerate() {
            let comma = if index + 1 == rules.len() { "" } else { "," };
            let _ = writeln!(
                out,
                "            {{\"id\": {}, \"name\": {}}}{comma}",
                quoted(id),
                quoted(id)
            );
        }
        out.push_str("          ]\n");
        out.push_str("        }\n");
    }
    out.push_str("      },\n");
    if records.is_empty() {
        out.push_str("      \"results\": []\n");
    } else {
        out.push_str("      \"results\": [\n");
        for (index, record) in records.iter().enumerate() {
            render_result(&mut out, record);
            out.push_str(if index + 1 == records.len() {
                "        }\n"
            } else {
                "        },\n"
            });
        }
        out.push_str("      ]\n");
    }
    out.push_str("    }\n");
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}

/// One SARIF `result` object (opening brace already at result indent;
/// the caller appends the closing brace and comma).
fn render_result(out: &mut String, record: &DiagnosticRecord) {
    out.push_str("        {\n");
    let mut fields: Vec<String> = Vec::new();
    if let Some(code) = &record.code {
        fields.push(format!("\"ruleId\": {}", quoted(code)));
    }
    fields.push(format!("\"level\": {}", quoted(level(record.severity))));
    fields.push(format!(
        "\"message\": {{\"text\": {}}}",
        quoted(&record.message)
    ));
    if let Some(file) = &record.file {
        let mut location = format!(
            "\"locations\": [\n            {{\n              \"physicalLocation\": {{\n                \"artifactLocation\": {{\"uri\": {}}}",
            quoted(file)
        );
        if let Some(line) = record.line {
            let _ = write!(
                location,
                ",\n                \"region\": {{\"startLine\": {line}"
            );
            if let Some(column) = record.column {
                let _ = write!(location, ", \"startColumn\": {column}");
            }
            location.push('}');
        }
        location.push_str("\n              }\n            }\n          ]");
        fields.push(location);
    }
    for (index, field) in fields.iter().enumerate() {
        let comma = if index + 1 == fields.len() {
            "\n"
        } else {
            ",\n"
        };
        let _ = write!(out, "          {field}{comma}");
    }
}

/// Render captured stderr text as a structured document to `output`
/// (or stdout), overlaying typed records on their text-parsed
/// counterparts (same merge and fallback rule as the facade). A failed
/// file write reports on `stderr` and loses the document; the compile
/// exit code is the caller's to keep.
#[expect(
    clippy::too_many_arguments,
    reason = "matches emit_structured's parameter surface plus the typed-record overlay slice"
)]
pub fn emit_structured_with_records(
    format: DiagnosticsFormat,
    tool_name: &str,
    tool_version: &str,
    captured: &str,
    typed: &[ReportedRecord],
    output: Option<&std::path::Path>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) {
    let parsed = parse_text_diagnostics(captured);
    let records = merge_reported_records(&parsed, typed);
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

/// Distinct record codes in first-appearance order (SARIF `rules`).
fn rule_ids(records: &[DiagnosticRecord]) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    for record in records {
        if let Some(code) = record.code.as_deref()
            && !ids.contains(&code)
        {
            ids.push(code);
        }
    }
    ids
}
