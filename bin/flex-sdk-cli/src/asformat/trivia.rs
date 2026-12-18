//! The lossless trivia layer (FLEX-21 slice 1).
//!
//! `asc-frontend`'s lexer drops comments and whitespace, but every
//! token carries its byte span, so the dropped text is exactly the
//! gap between consecutive token spans (plus the leading gap before
//! the first token and the trailing gap after the last one).
//! Rebuilding `gap + token text + gap + …` reproduces the input byte
//! for byte; see the audit tests in
//! `crates/asc-frontend/tests/unit/trivia_audit.rs`.
//!
//! This module classifies each gap into segments so the formatter can
//! preserve comments verbatim while normalizing the whitespace around
//! them. Nothing here re-lexes: classification trusts the spans the
//! real lexer produced, and anything it cannot classify is an error.

use crate::asformat::error::FormatError;
use asc_frontend::lexer::Token;

/// One piece of inter-token trivia.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A run of `' '`, `'\t'`, `'\r'`, `'\n'`, `'\u{C}'`.
    Whitespace(String),
    /// `// …` up to (not including) the line terminator.
    LineComment(String),
    /// `/* … */` including both delimiters, possibly multi-line.
    BlockComment(String),
    /// One other character the scanner skips: a leading BOM or a C0
    /// control. Kept verbatim and never treated as spacing.
    Other(String),
}

/// Split one inter-token gap into segments. The segments concatenate
/// back to `gap` exactly.
pub fn split_gap(gap: &str) -> Result<Vec<Segment>, FormatError> {
    let mut segments = Vec::new();
    let mut rest = gap;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("//") {
            let end = after.find(['\n', '\r']).unwrap_or(after.len());
            let (body, tail) = after.split_at(end);
            segments.push(Segment::LineComment(format!("//{body}")));
            rest = tail;
        } else if rest.starts_with("/*") {
            let Some(close) = rest[2..].find("*/") else {
                return Err(FormatError::Unsupported(
                    "unterminated block comment in trivia gap".to_string(),
                ));
            };
            let end = close + 4;
            segments.push(Segment::BlockComment(rest[..end].to_string()));
            rest = &rest[end..];
        } else {
            let first = rest
                .chars()
                .next()
                .ok_or_else(|| FormatError::Unsupported("empty trivia remainder".to_string()))?;
            if matches!(first, ' ' | '\t' | '\r' | '\n' | '\u{C}') {
                let end = rest
                    .char_indices()
                    .find(|(_, c)| !matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{C}'))
                    .map_or(rest.len(), |(i, _)| i);
                segments.push(Segment::Whitespace(rest[..end].to_string()));
                rest = &rest[end..];
            } else {
                segments.push(Segment::Other(first.to_string()));
                rest = &rest[first.len_utf8()..];
            }
        }
    }
    Ok(segments)
}

/// Line terminators in a whitespace run (`\r\n` counts once).
#[must_use]
pub fn newline_count(whitespace: &str) -> usize {
    let mut count = 0;
    let mut chars = whitespace.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => count += 1,
            '\r' => {
                count += 1;
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    count
}

/// The source text of one token (its exact slice, quotes and escapes
/// included — the decoded payload in `TokenKind` is lossy).
#[must_use]
pub fn token_text<'a>(src: &'a str, tok: &Token) -> &'a str {
    &src[tok.span.offset..tok.span.end()]
}

/// Rebuild `src` from token slices interleaved with their gaps.
/// Identity for any tokenization of `src`; the formatter's starting
/// invariant, asserted by the trivia tests.
#[must_use]
pub fn reconstruct(src: &str, toks: &[Token]) -> String {
    let mut out = String::with_capacity(src.len());
    let mut prev_end = 0;
    for tok in toks {
        out.push_str(&src[prev_end..tok.span.offset]);
        out.push_str(token_text(src, tok));
        prev_end = tok.span.end();
    }
    out.push_str(&src[prev_end..]);
    out
}
