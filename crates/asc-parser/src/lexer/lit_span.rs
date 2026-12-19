//! Span-carried literal payloads (FLEX-331): `LitSpan` ranges and
//! the `Token` resolution helpers companion to `token::TokenKind`.
//!
//! Literal tokens record byte ranges into the lexed source instead
//! of allocating a fresh `String` per literal; consumers resolve the
//! text against the source they tokenized through these helpers.

use super::token::{Token, TokenKind};

/// Byte range of one literal payload inside the tokenized source
/// (offset + length, no owned text).
///
/// Literal tokens are span-carried (FLEX-331, item R6 of
/// `docs/workflow/rascal-vs-flex-architecture.md` section 10): the
/// lexer records where a `Number`/`Str`/regex payload lives in the
/// source instead of allocating a fresh `String` per literal, and
/// the text is materialized on demand against that source (the
/// parser's per-file context owns the source text; see
/// [`Token::number_text`], [`Token::string_text`],
/// [`Token::regex_texts`]). Out-of-range ranges (a token resolved
/// against a different source) resolve to `""` rather than panic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LitSpan {
    pub offset: usize,
    pub len: usize,
}

impl LitSpan {
    /// The raw source slice for this range (`""` when out of range).
    #[must_use]
    pub fn text<'s>(&self, src: &'s str) -> &'s str {
        src.get(self.offset..self.offset.saturating_add(self.len))
            .unwrap_or("")
    }
}

impl Token {
    /// Raw numeric-literal text resolved against the source this
    /// token was lexed from (`None` for non-number tokens).
    #[must_use]
    pub fn number_text<'s>(&self, src: &'s str) -> Option<&'s str> {
        match &self.kind {
            TokenKind::Number(span) => Some(span.text(src)),
            _ => None,
        }
    }

    /// Decoded string-literal text (escapes processed, mirroring the
    /// scanner's string states) resolved against the source this
    /// token was lexed from (`None` for non-string tokens). Borrows
    /// the source when the raw contents contain no backslash;
    /// allocates the decoded text otherwise.
    #[must_use]
    pub fn string_text<'s>(&self, src: &'s str) -> Option<std::borrow::Cow<'s, str>> {
        match &self.kind {
            TokenKind::Str(span) => Some(super::string::decode_string_escapes(span.text(src))),
            _ => None,
        }
    }

    /// `(pattern, flags)` raw text resolved against the source this
    /// token was lexed from (`None` for non-regex tokens).
    #[must_use]
    pub fn regex_texts<'s>(&self, src: &'s str) -> Option<(&'s str, &'s str)> {
        match &self.kind {
            TokenKind::Regex { pattern, flags } => Some((pattern.text(src), flags.text(src))),
            _ => None,
        }
    }
}
