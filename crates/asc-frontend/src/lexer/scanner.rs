//! The `tokenize` driver (mirrors `Scanner.nexttoken` looping).

use super::cursor::Cursor;
use super::token::{LexError, Token};

/// Tokenize a full compilation unit, mirroring `Scanner.nexttoken` looping.
///
/// Returns the token stream ending with a single `Eof` token.
pub fn tokenize(src: &str) -> Result<Vec<Token>, LexError> {
    Cursor::new(src).run()
}

/// Tokenize with recovery: every lexical error is collected, the
/// offending char skipped, and scanning continues (mirrors the reference,
/// which reports all errors). The stream past an error is approximate.
#[must_use]
pub fn tokenize_all(src: &str) -> (Vec<Token>, Vec<LexError>) {
    Cursor::new(src).run_all()
}
