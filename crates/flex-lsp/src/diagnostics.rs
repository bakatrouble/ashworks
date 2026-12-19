//! `publishDiagnostics` computation.
//!
//! Every source diagnostic is first normalized to a
//! `flex-compiler-core` [`DiagnosticRecord`] (the shared
//! structured-diagnostics type, `docs/workflow/structured-diagnostics.md`),
//! then mapped to an LSP range through the document text:
//!
//! * ActionScript parse errors carry a byte `offset`, so their
//!   range is offset-derived (exact in the negotiated encoding).
//! * Semantic `CheckDiagnostic`s (converted with
//!   [`DiagnosticRecord::from_check_diagnostic`]) and MXML parse
//!   errors carry a 1-based line and a char-based column; the
//!   column is re-resolved against the line text and then
//!   encoded in the negotiated encoding.
//! * Unpositioned records pin to the start of the file.
//!
//! Documents carrying AS2-only markers (`onClipEvent(`,
//! `tellTarget(`, `ifFrameLoaded(`, `#include`, `intrinsic
//! class/function`) are diagnosed through the `flex-as2`
//! frontend instead (syntax level; FLEX-324).
//!
//! ActionScript semantic checks run through
//! `asc-frontend::semantics::validate::check_sources_both` over
//! every open `.as` document (URI order), filtered to the document
//! being published — the same sibling-source entry the driver
//! uses, without a full project compile. When the document does
//! not parse, only the parse errors publish (the checker skips
//! unparseable files itself). MXML publishes `flex-mxml` parse
//! diagnostics plus `<fx:Script>`/`<mx:Script>` fragment parse
//! diagnostics (see [`script_records`]): fragments are parse-only
//! — no semantic check runs on them, because without the
//! generated component class (its members, id bindings, imports)
//! a fragment scope would fabricate undefined-name diagnostics.
//! MXML generation validation remains a follow-up (see
//! `docs/workflow/lsp.md`).
//!
//! Output order is deterministic: by range start, severity,
//! message, and code; exact duplicates collapse.

use asc_frontend::AscCode;
use flex_driver::structdiag::{DiagnosticRecord, Severity};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{self, LspPosition, PositionEncoding};

/// One LSP `Diagnostic` in ready-to-send shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LspDiagnostic {
    start: LspPosition,
    end: LspPosition,
    /// LSP severity: 1 = Error, 2 = Warning.
    severity: u32,
    message: String,
    code: Option<String>,
}

impl LspDiagnostic {
    /// The `textDocument/publishDiagnostics` element shape.
    fn to_json(&self) -> Value {
        let mut diagnostic = json!({
            "range": {
                "start": {"line": self.start.line, "character": self.start.character},
                "end": {"line": self.end.line, "character": self.end.character},
            },
            "severity": self.severity,
            "message": self.message,
        });
        if let Some(code) = &self.code {
            diagnostic["code"] = Value::String(code.clone());
        }
        diagnostic
    }
}

/// A record plus the byte offset it was anchored at, when the
/// source diagnostic carried one (AS parse errors).
pub(crate) struct Anchored {
    pub(crate) record: DiagnosticRecord,
    pub(crate) offset: Option<usize>,
}

/// Compute the diagnostics to publish for `doc` given every open
/// document (the semantic checker's sibling set).
pub(crate) fn compute(
    doc: &Document,
    docs: &DocumentStore,
    encoding: PositionEncoding,
) -> Vec<LspDiagnostic> {
    let anchored = match doc.kind() {
        DocumentKind::ActionScript => as_records(doc, docs),
        DocumentKind::Mxml => {
            let mut records = mxml_records(doc);
            records.extend(script_records(doc));
            records
        }
        DocumentKind::Other => Vec::new(),
    };
    let mut diagnostics: Vec<LspDiagnostic> = anchored
        .iter()
        .map(|item| to_lsp_diagnostic(&doc.text, item, encoding))
        .collect();
    diagnostics.sort_by(|a, b| {
        (a.start, a.severity, &a.message, &a.code, a.end)
            .cmp(&(b.start, b.severity, &b.message, &b.code, b.end))
    });
    diagnostics.dedup();
    diagnostics
}

/// The `publishDiagnostics` diagnostics array for `doc`.
pub(crate) fn to_json_array(
    doc: &Document,
    docs: &DocumentStore,
    encoding: PositionEncoding,
) -> Vec<Value> {
    compute(doc, docs, encoding)
        .iter()
        .map(LspDiagnostic::to_json)
        .collect()
}

fn to_lsp_diagnostic(text: &str, item: &Anchored, encoding: PositionEncoding) -> LspDiagnostic {
    let record = &item.record;
    let offset = match item.offset {
        Some(offset) => offset.min(text.len()),
        None => match record.line {
            Some(line) => positions::line_col_to_offset(text, line, record.column.unwrap_or(1)),
            None => 0,
        },
    };
    let (start, end) = positions::range_at_offset(text, offset, encoding);
    LspDiagnostic {
        start,
        end,
        severity: match record.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        },
        message: record.message.clone(),
        code: record.code.clone(),
    }
}

fn as_records(doc: &Document, docs: &DocumentStore) -> Vec<Anchored> {
    if crate::as2_diag::looks_like_as2(&doc.text) {
        return crate::as2_diag::as2_records(doc);
    }
    match asc_frontend::parser::parse_all(&doc.text) {
        Ok(_) => check_records(doc, docs),
        Err(errors) => errors
            .into_iter()
            .map(|error| Anchored {
                record: DiagnosticRecord {
                    file: Some(doc.path.clone()),
                    line: (error.line > 0).then_some(error.line),
                    column: (error.column > 0).then_some(error.column),
                    severity: Severity::Error,
                    message: error.message.clone(),
                    code: asc_code_name(error.code),
                    target: None,
                    byte_span: Some((error.offset, error.offset)),
                },
                offset: Some(error.offset),
            })
            .collect(),
    }
}

fn check_records(doc: &Document, docs: &DocumentStore) -> Vec<Anchored> {
    let siblings: Vec<(&str, &str)> = docs
        .values()
        .filter(|other| other.kind() == DocumentKind::ActionScript)
        .map(|other| (other.path.as_str(), other.text.as_str()))
        .collect();
    let (errors, warnings) = asc_frontend::semantics::validate::check_sources_both(&siblings, true);
    errors
        .iter()
        .chain(warnings.iter())
        .filter(|diagnostic| diagnostic.path == doc.path)
        .map(|diagnostic| Anchored {
            record: DiagnosticRecord::from_check_diagnostic(diagnostic),
            offset: None,
        })
        .collect()
}

fn asc_code_name(code: AscCode) -> Option<String> {
    // Same rule-id spelling as `DiagnosticRecord::from_asc_diagnostic`.
    (code != AscCode::Uncoded).then(|| format!("{code:?}"))
}

fn mxml_records(doc: &Document) -> Vec<Anchored> {
    match flex_mxml::parse_all(&doc.text) {
        Ok(_) => Vec::new(),
        Err(errors) => errors
            .into_iter()
            .map(|error| {
                let (line, column) = mxml_position(&error);
                Anchored {
                    record: DiagnosticRecord {
                        file: Some(doc.path.clone()),
                        line,
                        column,
                        severity: Severity::Error,
                        message: error.to_string(),
                        code: None,
                        target: None,
                        byte_span: None,
                    },
                    offset: None,
                }
            })
            .collect(),
    }
}

/// 1-based `(line, column)` for an MXML parse error, where the
/// variant carries one; line-only variants keep `column: None`
/// (the LSP range then starts at that line's first character).
fn mxml_position(error: &flex_mxml::ParseError) -> (Option<u32>, Option<u32>) {
    use flex_mxml::ParseError;
    let positioned = |line: u32, column: u32| (some_positive(line), some_positive(column));
    match error {
        ParseError::EmptyDocument { line, col }
        | ParseError::MismatchedEnd { line, col, .. }
        | ParseError::InvalidToken { line, col, .. }
        | ParseError::ScannerError { line, col, .. }
        | ParseError::UnexpectedElementAt { line, col, .. }
        | ParseError::TrailingContent { line, col }
        | ParseError::TrailingText { line, col }
        | ParseError::WhitespaceBeforePi { line, col }
        | ParseError::ConflictingLanguageNamespace { line, col, .. }
        | ParseError::InlineSecondRoot { line, col, .. } => positioned(*line, *col),
        ParseError::BindingInDeclarations { line, .. }
        | ParseError::VectorTypeRequired { line }
        | ParseError::StateNameRequired { line }
        | ParseError::ClassNameInvalid { line }
        | ParseError::ClassNameSpecifiedMoreThanOnce { line }
        | ParseError::DefinitionNameRequired { line } => (some_positive(*line), None),
        ParseError::Xml(_)
        | ParseError::PrologContent
        | ParseError::UnexpectedEnd
        | ParseError::PrematureEndOfFile
        | ParseError::XmlSingleRoot => (None, None),
    }
}

fn some_positive(value: u32) -> Option<u32> {
    (value > 0).then_some(value)
}

/// Parse `<fx:Script>`/`<mx:Script>` fragment diagnostics for an
/// MXML document, anchored at document byte offsets
/// (`fragment start + error offset`, so the usual offset path in
/// [`to_lsp_diagnostic`] yields exact negotiated-encoding ranges). Parse-only
/// (see module docs); external `source=` scripts are out of
/// scope, as are bodies the scrape cannot delimit.
fn script_records(doc: &Document) -> Vec<Anchored> {
    let mut out = Vec::new();
    for (start, fragment) in script_bodies(&doc.text) {
        let Err(errors) = asc_frontend::parser::parse_script_body_all(fragment) else {
            continue;
        };
        for error in errors {
            out.push(Anchored {
                record: DiagnosticRecord {
                    file: Some(doc.path.clone()),
                    line: (error.line > 0).then_some(error.line),
                    column: (error.column > 0).then_some(error.column),
                    severity: Severity::Error,
                    message: error.message.clone(),
                    code: asc_code_name(error.code),
                    target: None,
                    byte_span: Some((start + error.offset, start + error.offset)),
                },
                offset: Some(start + error.offset),
            });
        }
    }
    out
}

/// Inline `<fx:Script>`/`<mx:Script>` bodies as `(document byte
/// offset, fragment)` pairs, mirroring the compiler adapter's
/// scrape (`flex-compiler-core` `bindings::scrape::script_bodies`,
/// crate-private there) with offsets tracked: the first `</`
/// after the opening tag closes the body, CDATA wrappers are
/// unwrapped to their inner range, self-closing and external
/// (`source=`) tags contribute no body. Text-based, so bodies
/// are found even when the MXML itself does not parse.
pub(crate) fn script_bodies(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let next = ["<fx:Script", "<mx:Script"]
            .into_iter()
            .filter_map(|tag| text[i..].find(tag).map(|at| (at, tag)))
            .min_by_key(|(at, _)| *at);
        let Some((rel, _)) = next else {
            break;
        };
        let open = i + rel;
        let Some(tag_end) = tag_end(text, open) else {
            break;
        };
        let tag = &text[open..tag_end];
        if tag.ends_with("/>") {
            i = tag_end;
            continue;
        }
        let Some(close_rel) = text[tag_end..].find("</") else {
            break;
        };
        let raw_end = tag_end + close_rel;
        if script_source(tag).is_none() {
            out.push(cdata_unwrap(text, tag_end, raw_end));
        }
        i = raw_end;
    }
    out
}

/// The `(offset, fragment)` a raw script region maps to after
/// CDATA unwrapping (the scrape's `find("<![CDATA[")` /
/// `rfind("]]>")` rule, offset-preserving).
fn cdata_unwrap(text: &str, start: usize, end: usize) -> (usize, &str) {
    let raw = &text[start..end];
    let Some(cdata) = raw.find("<![CDATA[") else {
        return (start, raw);
    };
    let inner_start = start + cdata + "<![CDATA[".len();
    let inner = &text[inner_start..end];
    let inner_end = inner.rfind("]]>").map_or(end, |at| inner_start + at);
    (inner_start, &text[inner_start..inner_end])
}

/// End offset (just past `>`) of the tag opening at `open`
/// (quote-aware; mirrors the scrape's `tag_end`).
fn tag_end(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// The `source="path"` of a `<Script>` tag, if any (single/double
/// quotes, whitespace around `=` allowed, boundary-checked like
/// the scrape's `script_source`).
fn script_source(tag: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(rel) = tag.get(i..).and_then(|rest| rest.find("source")) else {
            break;
        };
        let at = i + rel;
        let prev_ok = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        let mut j = at + "source".len();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if !prev_ok || bytes.get(j) != Some(&b'=') {
            i = at + 1;
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let Some(q) = bytes.get(j).copied().filter(|&b| b == b'"' || b == b'\'') else {
            i = j;
            continue;
        };
        let start = j + 1;
        let Some(end_rel) = tag.get(start..).and_then(|rest| rest.find(q as char)) else {
            break;
        };
        return Some(tag[start..start + end_rel].to_string());
    }
    None
}
