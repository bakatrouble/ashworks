//! Operator and punctuation scanning (mirrors the `Tokens` switch).

use super::cursor::Cursor;
use super::regex::classify;
use super::token::{lex_error, push_token, sat_u32, LexError, TokenKind};

/// Scans one punctuation/operator token: longest match over the Java
/// `Tokens` single-, double- and triple-character spellings.
pub(crate) fn scan_punct(cur: &mut Cursor) -> Result<(), LexError> {
    let (start, start_line, start_col) = (cur.i, cur.line, cur.col);
    let c = cur.bytes[cur.i] as char;
    // Multi-char operators first.
    let three = cur.src.get(cur.i..cur.i + 3);
    let two = cur.src.get(cur.i..cur.i + 2);
    let (kind, adv): (TokenKind, usize) = match (three, two) {
        (Some("..."), _) => (TokenKind::DotDotDot, 3),
        (Some(">>>"), _) => (TokenKind::ShrU, 3),
        (Some("==="), _) => (TokenKind::EqEqEq, 3),
        (Some("!=="), _) => (TokenKind::BangEqEq, 3),
        (Some("<<="), _) => (TokenKind::ShlAssign, 3),
        (Some(">>="), _) => (TokenKind::ShrAssign, 3),
        (Some(">>>="), _) => (TokenKind::ShrUAssign, 4),
        _ => match two {
            Some("::") => (TokenKind::ColonColon, 2),
            Some("..") => (TokenKind::DotDot, 2),
            Some("=>") => (TokenKind::Arrow, 2),
            Some("==") => (TokenKind::EqEq, 2),
            Some("!=") => (TokenKind::BangEq, 2),
            Some("<=") => (TokenKind::LtEq, 2),
            Some(">=") => (TokenKind::GtEq, 2),
            Some("&&") => (TokenKind::AmpAmp, 2),
            Some("||") => (TokenKind::PipePipe, 2),
            Some("<<") => (TokenKind::Shl, 2),
            Some(">>") => (TokenKind::Shr, 2),
            Some("++") => (TokenKind::PlusPlus, 2),
            Some("--") => (TokenKind::MinusMinus, 2),
            Some("+=") => (TokenKind::PlusAssign, 2),
            Some("-=") => (TokenKind::MinusAssign, 2),
            Some("*=") => (TokenKind::StarAssign, 2),
            Some("/=") => (TokenKind::SlashAssign, 2),
            Some("%=") => (TokenKind::PercentAssign, 2),
            Some("&=") => (TokenKind::AmpAssign, 2),
            Some("|=") => (TokenKind::PipeAssign, 2),
            Some("^=") => (TokenKind::CaretAssign, 2),
            _ => match c {
                '(' => (TokenKind::LParen, 1),
                ')' => (TokenKind::RParen, 1),
                '{' => (TokenKind::LBrace, 1),
                '}' => (TokenKind::RBrace, 1),
                '[' => (TokenKind::LBracket, 1),
                ']' => (TokenKind::RBracket, 1),
                '@' => (TokenKind::At, 1),
                ';' => (TokenKind::Semi, 1),
                ',' => (TokenKind::Comma, 1),
                ':' => (TokenKind::Colon, 1),
                '.' => (TokenKind::Dot, 1),
                '?' => (TokenKind::Question, 1),
                '=' => (TokenKind::Assign, 1),
                '+' => (TokenKind::Plus, 1),
                '-' => (TokenKind::Minus, 1),
                '*' => (TokenKind::Star, 1),
                '/' => (TokenKind::Slash, 1),
                '%' => (TokenKind::Percent, 1),
                '<' => (TokenKind::Lt, 1),
                '>' => (TokenKind::Gt, 1),
                '&' => (TokenKind::Amp, 1),
                '|' => (TokenKind::Pipe, 1),
                '^' => (TokenKind::Caret, 1),
                '!' => (TokenKind::Bang, 1),
                '~' => (TokenKind::Tilde, 1),
                _ => {
                    // No viable operator: the reference reports the bare
                    // `kError_Lexical_SyntaxError` here and keeps scanning
                    // (multi-error recovery surfaces the rest).
                    return Err(lex_error(start, start_line, start_col, "Syntax error."));
                }
            },
        },
    };
    // `>>>` matched above as 3 chars; `>>>=` needs 4.
    let adv = if cur.src.get(cur.i..cur.i + 4) == Some(">>>=") {
        4
    } else {
        adv
    };
    let kind = if cur.src.get(cur.i..cur.i + 4) == Some(">>>=") {
        TokenKind::ShrUAssign
    } else {
        kind
    };
    cur.col += sat_u32(adv);
    cur.i += adv;
    cur.prev = classify(&kind);
    cur.out.push(push_token(
        kind,
        adv,
        start,
        start_line,
        start_col,
        cur.newline_before,
    ));
    cur.newline_before = false;
    Ok(())
}
