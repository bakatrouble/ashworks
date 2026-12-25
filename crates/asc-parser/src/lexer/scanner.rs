//! The `tokenize` driver (mirrors `Scanner.nexttoken` looping).

use super::cursor::Cursor;
use super::gaps::Gap;
use super::token::{LexError, Token, TokenKind};
use crate::diag::AscCode;

/// Maximum tokens in one unit (each token is ≥1 source byte, so this also
/// bounds the token vector at ~4M entries for any in-memory source).
pub const MAX_TOKENS: usize = 4_000_000;
/// Maximum identifier/number literal length in bytes.
pub const MAX_IDENT_LEN: usize = 64 * 1024;
/// Maximum string/regex literal length in bytes.
pub const MAX_LITERAL_LEN: usize = 16 * 1024 * 1024;

/// First allocation-cap violation in a token stream: `(index, error)`.
fn cap_violation(toks: &[Token], src: &str) -> Option<(usize, LexError)> {
    for (i, tok) in toks.iter().enumerate() {
        if i >= MAX_TOKENS {
            return Some((i, at(tok, "too many tokens")));
        }
        let over = match &tok.kind {
            TokenKind::Ident(s) => s.len() > MAX_IDENT_LEN,
            TokenKind::Number(span) => span.len > MAX_IDENT_LEN,
            // The cap historically bounds the decoded text; decoded
            // length is at most the raw contents length, so only
            // over-long raw contents need the exact count.
            TokenKind::Str(span) => {
                span.len > MAX_LITERAL_LEN
                    && super::string::decoded_len(span.text(src)) > MAX_LITERAL_LEN
            }
            TokenKind::Regex { pattern, flags } => pattern.len + flags.len > MAX_LITERAL_LEN,
            _ => false,
        };
        if over {
            return Some((i, at(tok, "literal too long")));
        }
    }
    None
}

fn at(tok: &Token, message: &str) -> LexError {
    LexError {
        offset: tok.span.offset,
        line: tok.span.line,
        column: tok.span.column,
        message: message.to_string(),
        code: AscCode::Uncoded,
        found: None,
    }
}

/// Tokenize a full compilation unit, mirroring `Scanner.nexttoken` looping.
///
/// Returns the token stream ending with a single `Eof` token.
pub fn tokenize(src: &str) -> Result<Vec<Token>, LexError> {
    let toks = Cursor::new(src).run()?;
    if let Some((_, error)) = cap_violation(&toks, src) {
        return Err(error);
    }
    Ok(toks)
}

/// Tokenize with trivia recording: like [`tokenize`], plus one
/// [`Gap`] per token (including the trailing `Eof` gap). The tokens
/// are identical to [`tokenize`]'s; recording is opt-in so the
/// compiler path pays nothing for it. Formatters and the trivia
/// side table ([`crate::trivia`]) consume the gaps.
pub fn tokenize_with_trivia(src: &str) -> Result<(Vec<Token>, Vec<Gap>), LexError> {
    let (toks, gaps) = Cursor::new(src).run_with_trivia()?;
    if let Some((_, error)) = cap_violation(&toks, src) {
        return Err(error);
    }
    Ok((toks, gaps))
}

/// Tokenize with recovery and trivia recording: like
/// [`tokenize_all`], plus one [`Gap`] per token (truncation at the
/// allocation caps drains both vectors together).
#[must_use]
pub fn tokenize_all_with_trivia(src: &str) -> (Vec<Token>, Vec<Gap>, Vec<LexError>) {
    let (mut toks, mut gaps, mut errors) = Cursor::new(src).run_all_with_trivia();
    if let Some((idx, error)) = cap_violation(&toks, src) {
        let last = toks.len() - 1;
        if idx < last {
            toks.drain(idx..last);
            gaps.drain(idx..last);
        }
        errors.push(error);
    }
    (toks, gaps, errors)
}

/// Tokenize with recovery: every lexical error is collected, the
/// offending char skipped, and scanning continues (mirrors the reference,
/// which reports all errors). The stream past an error is approximate.
#[must_use]
pub fn tokenize_all(src: &str) -> (Vec<Token>, Vec<LexError>) {
    let (mut toks, mut errors) = Cursor::new(src).run_all();
    if let Some((idx, error)) = cap_violation(&toks, src) {
        // Truncate at the violation, keeping the trailing `Eof` token the
        // cursor appended, and surface the cap as a lex error.
        let last = toks.len() - 1;
        if idx < last {
            toks.drain(idx..last);
        }
        errors.push(error);
    }
    (toks, errors)
}
