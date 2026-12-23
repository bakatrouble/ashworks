//! Regex-vs-division lookback and regex scanning (mirrors `Scanner.slash_state`).

use super::token::{LexError, LitSpan, TokenKind, is_identifier_part_char};
use crate::diag::AscCode;

/// What the previous significant token was, driving the two contextual
/// lexing decisions (mirrors `Scanner`'s `lookback` + parser state together):
/// `/` is division only after `Div`; `<` opens an XML literal unless it
/// follows `Div` or `Primary` (both end a complete primary, so `<` there is
/// relational, exactly where the parser would not call `parseXMLLiteral`).
/// Comments and whitespace never change the class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PrevClass {
    Start,
    Div,
    Primary,
    Other,
}

pub(crate) fn classify(kind: &TokenKind) -> PrevClass {
    if allows_div_after(kind) {
        PrevClass::Div
    } else if allows_relational_after(kind) {
        PrevClass::Primary
    } else {
        PrevClass::Other
    }
}

/// `<` is relational after a complete primary (identifier/number/string/
/// regex/`)`/`]`/`}`/literal/`++`/`--`), mirroring the parser only calling
/// `parseXMLLiteral` in primary position.
pub(crate) fn allows_relational_after(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Ident(_)
            | TokenKind::Number(_)
            | TokenKind::Str(_)
            | TokenKind::Regex { .. }
            | TokenKind::RParen
            | TokenKind::RBracket
            | TokenKind::RBrace
            | TokenKind::KwTrue
            | TokenKind::KwFalse
            | TokenKind::KwNull
            | TokenKind::KwThis
            | TokenKind::KwSuper
            | TokenKind::PlusPlus
            | TokenKind::MinusMinus
    )
}

/// A `/` continues a division (or `/=`) only after these tokens, mirroring
/// `Scanner.slash_state`'s lookback set (`IDENTIFIER NUMBER RIGHTPAREN
/// RIGHTBRACE RIGHTBRACKET`). Everything else — strings included, faithfully
/// to the Java — opens a regex literal instead.
pub(crate) fn allows_div_after(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Ident(_)
            | TokenKind::Number(_)
            | TokenKind::RParen
            | TokenKind::RBrace
            | TokenKind::RBracket
    )
}

/// A failed regex scan: the diagnostic plus the offset to resume scanning
/// from. Java reports every regex failure at the opening `/` with the bare
/// `kError_Lexical_General` text, discards the `/body/` attempt, and resumes
/// in `start_state` right after the offending char with no token emitted
/// (so `/usr/` + `bin` surfaces as `b`-eaten, then `in` lexes as a keyword).
pub(crate) struct RegexFail {
    pub error: LexError,
    pub resume: usize,
}

/// Scan `/body/flags` starting at `start` (which holds `/`), mirroring
/// `Scanner.slashregexp_state` + `regexp_state`: `\` escapes the next char,
/// a bare newline ends the literal as an error, flags are the `g/i/m/s/x`
/// subset (each at most once), and any other identifier char after the body
/// is an invalid-flag error. Returns the token plus its byte length.
pub(crate) fn scan_regex(
    src: &str,
    start: usize,
    line: u32,
    column: u32,
) -> Result<(TokenKind, usize), RegexFail> {
    let bytes = src.as_bytes();
    let fail = |resume: usize| RegexFail {
        error: LexError {
            offset: start,
            line,
            column,
            message: "Syntax error.".to_string(),
            code: AscCode::Uncoded,
        },
        resume,
    };
    let mut j = start + 1;
    loop {
        let Some(&b) = bytes.get(j) else {
            return Err(fail(src.len()));
        };
        if b == b'\\' {
            if j + 1 >= bytes.len() {
                return Err(fail(src.len()));
            }
            j += 2;
            continue;
        }
        if b == b'/' {
            j += 1;
            break;
        }
        if b == b'\n' || b == b'\r' || b == 0 {
            // Resume past the line break (CRLF counts once).
            let mut resume = j + 1;
            if b == b'\r' && bytes.get(resume) == Some(&b'\n') {
                resume += 1;
            }
            return Err(fail(resume));
        }
        j += 1;
    }
    // Span-carried payloads: pattern is the raw range
    // between the slashes, flags the validated subset after it.
    let pattern = LitSpan {
        offset: start + 1,
        len: j - 1 - (start + 1),
    };
    let mut seen = [false; 5];
    let mut k = j;
    while k < bytes.len() {
        let idx = match bytes[k] as char {
            'g' => 0,
            'i' => 1,
            'm' => 2,
            's' => 3,
            'x' => 4,
            _ => break,
        };
        if seen[idx] {
            return Err(fail(k + 1));
        }
        seen[idx] = true;
        k += 1;
    }
    if let Some(ch) = src.get(k..).and_then(|rest| rest.chars().next())
        && is_identifier_part_char(ch)
    {
        return Err(fail(k + ch.len_utf8()));
    }
    let flags = LitSpan {
        offset: j,
        len: k - j,
    };
    Ok((TokenKind::Regex { pattern, flags }, k - start))
}
