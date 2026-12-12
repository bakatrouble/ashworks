//! Spike error type: a chumsky [`Error`] whose span is a *token-index*
//! range into the lexer's token stream.
//!
//! The slice input chumsky sees is `&[Token]` (trailing `Eof` stripped),
//! so spans are indices, not byte offsets. [`SpikeError::to_parse_error`]
//! maps an index back to the lexer's own span (line/column/offset) via
//! the full token vector, which is how the spike preserves the
//! production diagnostic positions byte-for-byte, including the
//! lexer's end-of-input position quirks.

use super::tokens::expected_found_message;
use crate::lexer::Token;
use crate::parser::ParseError;
use chumsky::error::{Error, LabelError};
use chumsky::prelude::SimpleSpan;
use chumsky::util::MaybeRef;
use chumsky::DefaultExpected;
use std::fmt;

/// One diagnostic in token-index space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpikeError {
    /// First token index the error points at (may equal the token count
    /// for end-of-input).
    pub start: usize,
    /// Exclusive end token index.
    pub end: usize,
    /// Production-style message text (for example
    /// `Syntax error: expecting rightparen before semicolon.`).
    pub message: String,
}

impl SpikeError {
    /// Build an error at one chumsky span.
    #[must_use]
    pub fn at(span: SimpleSpan<usize>, message: String) -> Self {
        Self {
            start: span.start,
            end: span.end,
            message,
        }
    }

    /// Convert to the production [`ParseError`] using token `idx`
    /// (clamped to the trailing `Eof` token at end of input).
    #[must_use]
    pub fn to_parse_error(&self, toks: &[Token]) -> ParseError {
        let tok = &toks[self.start.min(toks.len() - 1)];
        ParseError {
            offset: tok.span.offset,
            line: tok.span.line,
            column: tok.span.column,
            message: self.message.clone(),
        }
    }
}

impl fmt::Display for SpikeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "token {}: {}", self.start, self.message)
    }
}

impl<'a> Error<'a, &'a [Token]> for SpikeError {
    /// Keep the error that got furthest into the input (largest
    /// start); on a tie keep the later alternative's error.
    /// Production has no choice merging — it commits to one
    /// production — so the spike approximates commitment twice over:
    /// alternatives that consumed more input before failing are
    /// likelier the committed production (for example an object
    /// literal failing at a bad key beats the leaf dispatch failing
    /// at `{`), and builders order alternatives so the generic leaf
    /// error wins same-position ties.
    fn merge(self, other: Self) -> Self {
        if other.start >= self.start {
            other
        } else {
            self
        }
    }
}

impl<'a> LabelError<'a, &'a [Token], DefaultExpected<'a, Token>> for SpikeError {
    fn expected_found<E: IntoIterator<Item = DefaultExpected<'a, Token>>>(
        expected: E,
        found: Option<MaybeRef<'a, Token>>,
        span: SimpleSpan<usize>,
    ) -> Self {
        let found_tok = found.map(|m| match m {
            chumsky::util::Maybe::Ref(r) => (*r).clone(),
            chumsky::util::Maybe::Val(v) => v,
        });
        Self::at(span, expected_found_message(expected, found_tok.as_ref()))
    }
}
