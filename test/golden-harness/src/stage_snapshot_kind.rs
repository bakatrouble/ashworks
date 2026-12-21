//! Stage-snapshot render helpers (token-kind rendering for the
//! tokens tier, plus the shared `XmlRange` erasure), split out
//! for the layout cap.

use ash_asc_parser::lexer::{Token, TokenKind};

/// Render one token kind for the tokens tier. Literal payloads are
/// span-carried since , so they resolve against `src` here
/// and keep their `Debug` shapes (`Number("42")`,
/// `Str("…")` decoded, `Regex { pattern: "…", flags: "…" }`) — the
/// blessed goldens do not move for the allocation diet. All other
/// kinds render as derived `Debug`, unchanged.
#[must_use]
pub(crate) fn render_kind(token: &Token, src: &str) -> String {
    match &token.kind {
        TokenKind::Number(_) => {
            format!("Number({:?})", token.number_text(src).unwrap_or_default())
        }
        TokenKind::Str(_) => format!("Str({:?})", token.string_text(src).unwrap_or_default()),
        TokenKind::Regex { .. } => {
            let (pattern, flags) = token.regex_texts(src).unwrap_or_default();
            format!("Regex {{ pattern: {pattern:?}, flags: {flags:?} }}")
        }
        other => format!("{other:?}"),
    }
}

/// Erase `XmlRange { … }` payloads from rendered snapshot text
/// (general rule for both span-carrying tiers, applied at render).
///
/// Rationale: XML literals now render as the `XmlDoc` tree instead
/// of the flat part/segment lists (the `ash-ast` move), and every
/// XML node carries an `XmlRange`. Those byte/line/positions are
/// already pinned by the tokens tier (`@offset line:col+len`) and
/// by the enclosing `Expr` spans in the ast tier, so the payload
/// is erased here — the same treatment span payloads receive in
/// span-normalized Debug comparisons elsewhere. Verified at the
/// rebless: token offsets and NodeIds are unchanged and the facts
/// tier is byte-identical; only XML-literal lines move.
#[must_use]
pub(crate) fn erase_xml_ranges(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find("XmlRange {") {
        out.push_str(&rest[..idx]);
        out.push_str("XmlRange");
        let Some(end) = rest[idx..].find('}') else {
            out.push_str(&rest[idx + "XmlRange {".len()..]);
            return out;
        };
        rest = &rest[idx + end + 1..];
    }
    out.push_str(rest);
    out
}
