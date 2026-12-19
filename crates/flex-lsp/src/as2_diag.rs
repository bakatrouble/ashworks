//! AS2 document diagnostics via the `flex-as2` frontend
//! (FLEX-324 phase 4): documents carrying AS2-only markers are
//! routed here from `diagnostics::as_records` and diagnosed at
//! syntax level (whole-program resolve needs the on-disk source
//! set, which the LSP document store does not provide).

use crate::diagnostics::Anchored;
use crate::documents::Document;
use flex_driver::structdiag::{DiagnosticRecord, Severity};

/// AS2-only surface markers: documents containing these are
/// diagnosed through the `flex-as2` frontend instead of the AS3
/// parser (FLEX-324 phase 4). The set is deliberately narrow —
/// constructs that cannot appear in valid AS3 programs — so
/// AS3 documents are never rerouted here. `tellTarget(` as a
/// user-defined AS3 function name is the known false-positive
/// shape (accepted trade-off, design doc §10).
const AS2_MARKERS: &[&str] = &[
    "onClipEvent(",
    "tellTarget(",
    "ifFrameLoaded(",
    "#include",
    "intrinsic class",
    "intrinsic function",
];

pub(crate) fn looks_like_as2(text: &str) -> bool {
    AS2_MARKERS.iter().any(|m| text.contains(m))
}

/// AS2 parse diagnostics via `flex-as2` (syntax level only;
/// whole-program resolve needs the on-disk source set, which
/// the LSP document store does not provide — see the module
/// docs in `flex_as2`).
pub(crate) fn as2_records(doc: &Document) -> Vec<Anchored> {
    let bom_adjust = doc.text.len() - flex_as2::lexer::strip_bom(&doc.text).len();
    match flex_as2::parse_document(&doc.text, flex_as2::FileId::new(0), Some(doc.path.clone())) {
        Ok(_) => Vec::new(),
        Err(diags) => diags
            .into_iter()
            .map(|d| Anchored {
                record: DiagnosticRecord {
                    file: Some(doc.path.clone()),
                    line: d.line,
                    column: d.column,
                    severity: match d.severity {
                        flex_as2::Severity::Error => Severity::Error,
                        flex_as2::Severity::Warning => Severity::Warning,
                    },
                    message: d.message.clone(),
                    code: d.code.clone(),
                    target: None,
                    byte_span: d.span.map(|s| (s.start + bom_adjust, s.end + bom_adjust)),
                },
                offset: d.span.map(|s| s.start + bom_adjust),
            })
            .collect(),
    }
}
