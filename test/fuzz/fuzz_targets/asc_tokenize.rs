#![no_main]
//! Fuzz `asc_frontend::lexer::tokenize` (strict + recovery) on lossy text.
//!
//! Properties beyond "no panic": on success the stream respects the
//! allocation caps from `lexer::scanner` (token count, identifier and
//! literal lengths). Errors are typed `LexError`s.

use asc_frontend::lexer::scanner::{MAX_IDENT_LEN, MAX_LITERAL_LEN, MAX_TOKENS};
use asc_frontend::lexer::{tokenize, tokenize_all, TokenKind};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    if let Ok(toks) = tokenize(&text) {
        assert!(toks.len() <= MAX_TOKENS + 1, "token count over cap");
        for tok in &toks {
            match &tok.kind {
                TokenKind::Ident(s) => {
                    assert!(s.len() <= MAX_IDENT_LEN, "ident over cap");
                }
                // Span-carried payloads (FLEX-331): caps bound the
                // resolved text lengths.
                TokenKind::Number(span) => {
                    assert!(span.len <= MAX_IDENT_LEN, "number over cap");
                }
                TokenKind::Str(_) => assert!(
                    tok.string_text(&text)
                        .is_some_and(|s| s.len() <= MAX_LITERAL_LEN),
                    "string over cap"
                ),
                TokenKind::Regex { pattern, flags } => {
                    assert!(pattern.len + flags.len <= MAX_LITERAL_LEN, "regex over cap");
                }
                _ => {}
            }
        }
    }
    let (toks, _errors) = tokenize_all(&text);
    assert!(
        toks.len() <= MAX_TOKENS + 1,
        "recovery token count over cap"
    );
});
