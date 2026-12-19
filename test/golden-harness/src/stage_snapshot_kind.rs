//! Token-kind rendering for the stage-snapshot tokens tier
//! (FLEX-326), split out for the layout cap.

use asc_parser::lexer::{Token, TokenKind};

/// Render one token kind for the tokens tier. Literal payloads are
/// span-carried since FLEX-331, so they resolve against `src` here
/// and keep their pre-FLEX-331 `Debug` shapes (`Number("42")`,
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
