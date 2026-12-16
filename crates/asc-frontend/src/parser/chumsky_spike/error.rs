//! Spike error type: a chumsky [`Error`] whose span is a *token-index*
//! range into the lexer's token stream.
//!
//! The borrowing input chumsky sees is `TokenInput` (trailing `Eof`
//! stripped), so spans are indices, not byte offsets. Diagnostics keep
//! only a lightweight expected/found token description until the final
//! conversion, so speculative alternatives do not allocate messages.

use super::tokens::{expecting_message, format_expected_found};
use crate::diag::AscCode;
use crate::lexer::Token;
use crate::parser::ParseError;
use chumsky::DefaultExpected;
use chumsky::error::{Error, LabelError};
use chumsky::prelude::SimpleSpan;
use chumsky::util::{Maybe, MaybeRef};
use std::fmt;

/// Lazily formatted diagnostic text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpikeMessage {
    /// `expecting {expected} before {found}.`; `found` overrides the
    /// token at the error start (used when the found token is pending).
    Expected {
        expected: &'static str,
        found: Option<String>,
    },
    /// Fully formatted message.
    Text(String),
}

/// One diagnostic in token-index space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpikeError {
    /// First token index the error points at (may equal the token count
    /// for end-of-input).
    pub start: usize,
    /// Exclusive end token index.
    pub end: usize,
    pub message: SpikeMessage,
    /// ASC code stamped at the emitting production (default `Uncoded`,
    /// matching diagnostics that have no reference error code).
    pub code: AscCode,
}

impl SpikeError {
    /// Build an error at one chumsky span.
    #[must_use]
    pub fn at(span: SimpleSpan<usize>, message: String) -> Self {
        Self {
            start: span.start,
            end: span.end,
            message: SpikeMessage::Text(message),
            code: AscCode::Uncoded,
        }
    }

    /// Stamp the reference ASC code on this diagnostic.
    #[must_use]
    pub fn with_code(mut self, code: AscCode) -> Self {
        self.code = code;
        self
    }

    /// Expected-token error resolved against the token at `span.start`
    /// when the parse finishes; allocates nothing on the speculative path.
    #[must_use]
    pub fn expecting(span: SimpleSpan<usize>, expected: &'static str) -> Self {
        Self {
            start: span.start,
            end: span.end,
            message: SpikeMessage::Expected {
                expected,
                found: None,
            },
            code: AscCode::Uncoded,
        }
    }

    /// Fully formatted message, without allocating it earlier.
    #[must_use]
    pub fn text(span: SimpleSpan<usize>, message: String) -> Self {
        Self::at(span, message)
    }

    /// Convert to the production [`ParseError`] using token `idx`
    /// (clamped to the trailing `Eof` token at end of input).
    #[must_use]
    pub fn to_parse_error(&self, toks: &[Token]) -> ParseError {
        let tok = &toks[self.start.min(toks.len() - 1)];
        let message = match &self.message {
            SpikeMessage::Expected {
                expected,
                found: Some(found),
            } => format!("Syntax error: expecting {expected} before {found}."),
            SpikeMessage::Expected {
                expected,
                found: None,
            } => expecting_message(expected, &tok.kind),
            SpikeMessage::Text(text) => text.clone(),
        };
        ParseError {
            offset: tok.span.offset,
            line: tok.span.line,
            column: tok.span.column,
            message,
            // Codes are stamped at the emitting production; most spike
            // diagnostics stay `Uncoded`, lexical errors keep the lexer's
            // code, and coded rules (e.g. 1071) carry theirs here.
            code: self.code,
        }
    }
}

impl fmt::Display for SpikeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.message {
            SpikeMessage::Expected { expected, found } => {
                write!(
                    f,
                    "token {}: expecting {expected} before {found:?}",
                    self.start
                )
            }
            SpikeMessage::Text(text) => write!(f, "token {}: {text}", self.start),
        }
    }
}

impl<'a> Error<'a, &'a [Token]> for SpikeError {
    /// Keep the error that got furthest into the input (largest
    /// start); on a tie keep the later alternative's error.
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
        let names: Vec<String> = expected
            .into_iter()
            .map(|e| match e {
                DefaultExpected::Token(t) => match t {
                    Maybe::Ref(r) => r.kind.reference_name().to_string(),
                    Maybe::Val(v) => v.kind.reference_name().to_string(),
                },
                DefaultExpected::EndOfInput => "end of program".to_string(),
                // `any()` in the primary-position leaf parser means "an
                // identifier or literal"; the reference reports the
                // identifier class there (missing_primary_operand).
                DefaultExpected::Any => "identifier".to_string(),
                DefaultExpected::SomethingElse => "something else".to_string(),
                _ => "nothing else".to_string(),
            })
            .collect();
        let found_text = match found {
            Some(Maybe::Ref(r)) => r.kind.reference_found(),
            Some(Maybe::Val(v)) => v.kind.reference_found(),
            None => "end of program".to_string(),
        };
        Self::at(span, format_expected_found(&names, &found_text))
    }
}
