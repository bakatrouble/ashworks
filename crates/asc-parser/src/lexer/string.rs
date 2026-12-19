//! Quoted string scanning (mirrors `Scanner` string literal handling).
//!
//! Strict mode bails on the first error (today's `tokenize`/`parse`
//! single-error pipeline). Recovery mode (`tokenize_all`/`parse_all`)
//! mirrors `Scanner.skiperror` for the line-terminator cases: the string
//! still yields a `Str` token after skipping to the next `'` or EOF, so
//! the parser sees the same shape as the reference (e.g.
//! `var s:String = <STRING>` then EOS) instead of an approximate stream.

use super::cursor::Cursor;
use super::regex::classify;
use super::token::{TokenKind, lex_error, push_token, sat_u32};
use crate::diag::AscCode;

impl Cursor<'_> {
    /// Scans a quoted string literal.
    #[expect(
        clippy::too_many_lines,
        reason = "single token production mirroring Scanner's string states (escapes, recovery)"
    )]
    pub(crate) fn scan_string(&mut self) -> Result<(), super::token::LexError> {
        let (start, start_line, start_col, nl) = (self.i, self.line, self.col, self.newline_before);
        // String literal (single or double quotes, backslash escapes).
        let quote = self.bytes[self.i];
        self.i += 1;
        self.col += 1;
        let mut text = String::new();
        let mut closed = false;
        while self.i < self.bytes.len() {
            let b = self.bytes[self.i];
            if b == quote {
                self.i += 1;
                self.col += 1;
                closed = true;
                break;
            }
            if b == b'\\' {
                let nx = *self.bytes.get(self.i + 1).unwrap_or(&b'\\');
                let (pushed, adv) = match nx {
                    // Java `InputBuffer.copyReplaceStringEscapes`
                    // (`modules/asc/src/java/macromedia/asc/parser/
                    // InputBuffer.java:618-631`) also resolves b/f/v.
                    b'b' => ('\u{0008}', 2),
                    b'f' => ('\u{000C}', 2),
                    b'v' => ('\u{000B}', 2),
                    b'n' => ('\n', 2),
                    b't' => ('\t', 2),
                    b'r' => ('\r', 2),
                    b'u' => {
                        // \uXXXX escape.
                        let hex = self.src.get(self.i + 2..self.i + 6).unwrap_or("");
                        if let Ok(cp) = u32::from_str_radix(hex, 16) {
                            self.i += 4;
                            self.col += 4;
                            (char::from_u32(cp).unwrap_or('\u{FFFD}'), 2)
                        } else {
                            ('u', 2)
                        }
                    }
                    b'x' => {
                        // \xHH escape (two hex digits).
                        let hex = self.src.get(self.i + 2..self.i + 4).unwrap_or("");
                        if let Ok(cp) = u32::from_str_radix(hex, 16) {
                            self.i += 2;
                            self.col += 2;
                            (char::from_u32(cp).unwrap_or('\u{FFFD}'), 2)
                        } else {
                            ('x', 2)
                        }
                    }
                    other if other < 0x80 => (other as char, 2),
                    // Escaped multi-byte char: decode it instead of
                    // pushing `byte as char` mojibake and landing mid-char.
                    _ => match self
                        .src
                        .get(self.i + 1..)
                        .and_then(|rest| rest.chars().next())
                    {
                        Some(ch) => (ch, 1 + ch.len_utf8()),
                        None => ('\\', 1),
                    },
                };
                text.push(pushed);
                self.i += adv;
                self.col += sat_u32(adv);
                continue;
            }
            match self.src.get(self.i..).and_then(|rest| rest.chars().next()) {
                // The reference treats CR like LF here; CRLF counts once.
                Some('\n' | '\r') => {
                    if !self.recover {
                        return Err(lex_error(
                            start,
                            start_line,
                            start_col,
                            "Syntax error: A string literal must be terminated before the line break.",
                        )
                        .with_code(AscCode::LineTerminatorInStringLiteral));
                    }
                    self.deferred.push(
                        lex_error(
                            start,
                            start_line,
                            start_col,
                            "Syntax error: A string literal must be terminated before the line break.",
                        )
                        .with_code(AscCode::LineTerminatorInStringLiteral),
                    );
                    self.skip_to_quote_or_eof();
                    let kind = TokenKind::Str(text);
                    self.prev = classify(&kind);
                    self.out.push(push_token(
                        kind,
                        self.i.saturating_sub(start),
                        start,
                        start_line,
                        start_col,
                        nl,
                    ));
                    // The skip consumed the line breaks inside the token, so
                    // the next token is not line-initial for ASI (Java clears
                    // the flag when the string token is produced).
                    self.newline_before = false;
                    return Ok(());
                }
                Some(ch) => {
                    text.push(ch);
                    self.i += ch.len_utf8();
                    self.col += 1;
                }
                None => break,
            }
        }
        if !closed {
            if self.recover {
                // Mirrors `Scanner`: EOF inside a string reports
                // end-of-stream and yields EOS (our trailing `Eof`), so no
                // string token is emitted here.
                self.deferred.push(lex_error(
                    start,
                    start_line,
                    start_col,
                    "Syntax error: input ended before reaching the closing quotation mark for a string literal.",
                ));
                return Ok(());
            }
            return Err(lex_error(
                start,
                start_line,
                start_col,
                "Syntax error: input ended before reaching the closing quotation mark for a string literal.",
            ));
        }
        let kind = TokenKind::Str(text);
        self.prev = classify(&kind);
        self.out.push(push_token(
            kind,
            self.i - start,
            start,
            start_line,
            start_col,
            self.newline_before,
        ));
        self.newline_before = false;
        Ok(())
    }

    /// Java `skiperror` for the line-terminator cases: consume forward until
    /// the next `'` (either quote kind skips to `'`, matching the reference)
    /// or EOF, tracking lines. The consumed `'` (when found) belongs to the
    /// recovered token span.
    fn skip_to_quote_or_eof(&mut self) {
        while self.i < self.bytes.len() {
            let Some(ch) = self.src.get(self.i..).and_then(|rest| rest.chars().next()) else {
                break;
            };
            if ch == '\'' {
                self.i += 1;
                self.col += 1;
                break;
            }
            if ch == '\r' {
                // CRLF counts as one terminator.
                self.i += 1;
                if self.bytes.get(self.i) == Some(&b'\n') {
                    self.i += 1;
                }
                self.line += 1;
                self.col = 1;
                continue;
            }
            if ch == '\n' {
                self.i += 1;
                self.line += 1;
                self.col = 1;
                continue;
            }
            self.i += ch.len_utf8();
            self.col += 1;
        }
    }
}
