//! Format failures. A file that does not lex or parse is never
//! formatted (Royale's `asformat` default, `-ignore-parsing-problems`
//! off): the error carries the first diagnostic from the same
//! single-error pipeline the compiler driver uses.

use ash_asc_parser::lexer::LexError;
use ash_asc_parser::parser::ParseError;

/// Why a source text could not be formatted.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// Lexing failed after a successful parse gate. Defensive only:
    /// `format_source` parses first (which maps lex diagnostics to
    /// [`Parse`](FormatError::Parse)), so this is unreachable in
    /// practice and exists so a future token-stream change fails
    /// loudly instead of panicking.
    #[error(transparent)]
    Lex(#[from] LexError),
    /// Parsing failed; formatting is refused rather than guessed.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The trivia between two tokens could not be classified (for
    /// example an unterminated block comment in a gap). Reaching this
    /// after a successful tokenize would be a formatter bug, so it is
    /// an error, never a silent drop.
    #[error("unsupported trivia: {0}")]
    Unsupported(String),
    /// XML (MXML) parsing failed; formatting is refused rather
    /// than guessed.
    #[error("{0}")]
    Xml(String),
}
