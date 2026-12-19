//! Quoted string scanning (mirrors `Scanner` string literal handling).
//!
//! Strict mode bails on the first error (today's `tokenize`/`parse`
//! single-error pipeline). Recovery mode (`tokenize_all`/`parse_all`)
//! mirrors `Scanner.skiperror` for the line-terminator cases: the string
//! still yields a `Str` token after skipping to the next `'` or EOF, so
//! the parser sees the same shape as the reference (e.g.
//! `var s:String = <STRING>` then EOS) instead of an approximate stream.
//!
//! Payloads are span-carried (FLEX-331): the scanner records the raw
//! contents range between the quotes and decodes escapes only when a
//! consumer materializes the text ([`super::token::Token::string_text`],
//! via [`decode_string_escapes`]). Recovery-mode tokens carry the raw
//! contents up to the line break that aborted the literal, which
//! decodes to exactly the text the old eager scanner accumulated.

use super::cursor::Cursor;
use super::regex::classify;
use super::token::{LitSpan, TokenKind, lex_error, push_token, sat_u32};
use crate::diag::AscCode;
use std::borrow::Cow;

/// Yield the decoded chars of raw string-literal contents,
/// replicating the scanner's escape handling exactly: `\b`/`\f`/`\v`/
/// `\n`/`\t`/`\r`, `\uXXXX` and `\xHH` (invalid hex keeps the literal
/// `u`/`x` and reprocesses the following chars), any other ASCII
/// escape yields the escaped char, and a multi-byte escaped char
/// yields itself.
struct EscapeChars<'a> {
    raw: &'a str,
    bytes: &'a [u8],
    i: usize,
}

impl Iterator for EscapeChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        let b = *self.bytes.get(self.i)?;
        if b != b'\\' {
            let ch = self.raw[self.i..].chars().next()?;
            self.i += ch.len_utf8();
            return Some(ch);
        }
        let nx = self.bytes.get(self.i + 1).copied();
        let (ch, adv) = match nx {
            // Trailing backslash at end of the raw contents (the old
            // scanner defaulted the missing byte to `\`): yield `\`.
            None => ('\\', 2),
            Some(b'b') => ('\u{0008}', 2),
            Some(b'f') => ('\u{000C}', 2),
            Some(b'v') => ('\u{000B}', 2),
            Some(b'n') => ('\n', 2),
            Some(b't') => ('\t', 2),
            Some(b'r') => ('\r', 2),
            Some(b'u') => {
                let hex = self.raw.get(self.i + 2..self.i + 6).unwrap_or("");
                if let Ok(cp) = u32::from_str_radix(hex, 16) {
                    (
                        char::from_u32(cp).unwrap_or('\u{FFFD}'),
                        // 2 (`\u`) + 4 hex, as the scanner advanced.
                        6,
                    )
                } else {
                    ('u', 2)
                }
            }
            Some(b'x') => {
                let hex = self.raw.get(self.i + 2..self.i + 4).unwrap_or("");
                if let Ok(cp) = u32::from_str_radix(hex, 16) {
                    (
                        char::from_u32(cp).unwrap_or('\u{FFFD}'),
                        // 2 (`\x`) + 2 hex, as the scanner advanced.
                        4,
                    )
                } else {
                    ('x', 2)
                }
            }
            Some(other) if other < 0x80 => (other as char, 2),
            // Escaped multi-byte char: decode it instead of
            // landing mid-char.
            Some(_) => match self.raw[self.i + 1..].chars().next() {
                Some(ch) => (ch, 1 + ch.len_utf8()),
                None => ('\\', 1),
            },
        };
        self.i += adv;
        Some(ch)
    }
}

fn escape_chars(raw: &str) -> EscapeChars<'_> {
    EscapeChars {
        raw,
        bytes: raw.as_bytes(),
        i: 0,
    }
}

/// Decode raw string-literal contents (the bytes between the
/// quotes). Borrows `raw` unchanged when it contains no backslash.
#[must_use]
pub fn decode_string_escapes(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return Cow::Borrowed(raw);
    }
    Cow::Owned(escape_chars(raw).collect())
}

/// Byte length of the decoded text for raw contents, without
/// building it (allocation-cap checks on over-long literals).
#[must_use]
pub(crate) fn decoded_len(raw: &str) -> usize {
    if !raw.contains('\\') {
        return raw.len();
    }
    escape_chars(raw).map(char::len_utf8).sum()
}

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
        let content_start = start + 1;
        self.i += 1;
        self.col += 1;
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
                // Advance-only mirror of the decode rules in
                // `EscapeChars` (same advances keep `i`/`col` in
                // lockstep with the old eager scanner).
                let nx = *self.bytes.get(self.i + 1).unwrap_or(&b'\\');
                let adv = match nx {
                    b'u' => {
                        let hex = self.src.get(self.i + 2..self.i + 6).unwrap_or("");
                        if u32::from_str_radix(hex, 16).is_ok() {
                            6
                        } else {
                            2
                        }
                    }
                    b'x' => {
                        let hex = self.src.get(self.i + 2..self.i + 4).unwrap_or("");
                        if u32::from_str_radix(hex, 16).is_ok() {
                            4
                        } else {
                            2
                        }
                    }
                    other if other < 0x80 => 2,
                    // Escaped multi-byte char.
                    _ => match self
                        .src
                        .get(self.i + 1..)
                        .and_then(|rest| rest.chars().next())
                    {
                        Some(ch) => 1 + ch.len_utf8(),
                        None => 1,
                    },
                };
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
                    // The decoded contents end at the line break; the
                    // span-carried payload covers raw contents only.
                    let content_end = self.i;
                    self.skip_to_quote_or_eof();
                    let kind = TokenKind::Str(LitSpan {
                        offset: content_start,
                        len: content_end - content_start,
                    });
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
        let kind = TokenKind::Str(LitSpan {
            offset: content_start,
            len: self.i - 1 - content_start,
        });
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
