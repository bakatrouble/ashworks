//! `publishDiagnostics` computation.
//!
//! Every source diagnostic is first normalized to a
//! `flex-compiler-core` [`DiagnosticRecord`] (the shared
//! structured-diagnostics type, `docs/workflow/structured-diagnostics.md`),
//! then mapped to an LSP range through the document text:
//!
//! * ActionScript parse errors carry a byte `offset`, so their
//!   range is offset-derived (exact in UTF-16 units).
//! * Semantic `CheckDiagnostic`s (converted with
//!   [`DiagnosticRecord::from_check_diagnostic`]) and MXML parse
//!   errors carry a 1-based line and a char-based column; the
//!   column is re-resolved against the line text and then
//!   re-encoded as UTF-16.
//! * Unpositioned records pin to the start of the file.
//!
//! ActionScript semantic checks run through
//! `asc-frontend::semantics::validate::check_sources_both` over
//! every open `.as` document (URI order), filtered to the document
//! being published — the same sibling-source entry the driver
//! uses, without a full project compile. When the document does
//! not parse, only the parse errors publish (the checker skips
//! unparseable files itself). MXML publishes `flex-mxml` parse
//! diagnostics only: generation validation and embedded
//! `<fx:Script>` ActionScript are follow-ups (see
//! `docs/workflow/lsp.md`).
//!
//! Output order is deterministic: by range start, severity,
//! message, and code; exact duplicates collapse.

use asc_frontend::AscCode;
use flex_compiler_core::structdiag::{DiagnosticRecord, Severity};
use serde_json::{Value, json};

use crate::documents::{Document, DocumentKind, DocumentStore};
use crate::positions::{self, LspPosition};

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
struct Anchored {
    record: DiagnosticRecord,
    offset: Option<usize>,
}

/// Compute the diagnostics to publish for `doc` given every open
/// document (the semantic checker's sibling set).
pub(crate) fn compute(doc: &Document, docs: &DocumentStore) -> Vec<LspDiagnostic> {
    let anchored = match doc.kind() {
        DocumentKind::ActionScript => as_records(doc, docs),
        DocumentKind::Mxml => mxml_records(doc),
        DocumentKind::Other => Vec::new(),
    };
    let mut diagnostics: Vec<LspDiagnostic> = anchored
        .iter()
        .map(|item| to_lsp_diagnostic(&doc.text, item))
        .collect();
    diagnostics.sort_by(|a, b| {
        (a.start, a.severity, &a.message, &a.code, a.end)
            .cmp(&(b.start, b.severity, &b.message, &b.code, b.end))
    });
    diagnostics.dedup();
    diagnostics
}

/// The `publishDiagnostics` diagnostics array for `doc`.
pub(crate) fn to_json_array(doc: &Document, docs: &DocumentStore) -> Vec<Value> {
    compute(doc, docs)
        .iter()
        .map(LspDiagnostic::to_json)
        .collect()
}

fn to_lsp_diagnostic(text: &str, item: &Anchored) -> LspDiagnostic {
    let record = &item.record;
    let offset = match item.offset {
        Some(offset) => offset.min(text.len()),
        None => match record.line {
            Some(line) => positions::line_col_to_offset(text, line, record.column.unwrap_or(1)),
            None => 0,
        },
    };
    let (start, end) = positions::range_at_offset(text, offset);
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
