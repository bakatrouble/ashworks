//! Numeric literal scanning (mirrors the `Scanner` number states).

use super::cursor::Cursor;
use super::regex::classify;
use super::token::{LexError, TokenKind, lex_error, push_token, sat_u32};

impl Cursor<'_> {
    /// Scans a numeric literal: hex, decimal, float, exponent. Mirrors the
    /// `decimalinteger_state` / `decimal_state` split: at most one
    /// fractional part (`1.2.3` lexes `1.2` then `.3`, and the parser
    /// reports the stray `.3`), and `0x` needs a hex digit (bare `0xZZ`
    /// is a lexical error, like the reference).
    pub(crate) fn scan_number(&mut self) -> Result<(), LexError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        let mut j = self.i;
        if self.bytes[j] == b'0'
            && (self.bytes.get(j + 1) == Some(&b'x') || self.bytes.get(j + 1) == Some(&b'X'))
        {
            j += 2;
            let digits = j;
            while j < self.bytes.len() && (self.bytes[j] as char).is_ascii_hexdigit() {
                j += 1;
            }
            if j == digits {
                return Err(lex_error(start, start_line, start_col, "Syntax error."));
            }
        } else {
            while j < self.bytes.len() && self.bytes[j].is_ascii_digit() {
                j += 1;
            }
            if self.bytes.get(j) == Some(&b'.') {
                j += 1;
                while j < self.bytes.len() && self.bytes[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if self.bytes.get(j) == Some(&b'e') || self.bytes.get(j) == Some(&b'E') {
                let mut k = j + 1;
                if self.bytes.get(k) == Some(&b'+') || self.bytes.get(k) == Some(&b'-') {
                    k += 1;
                }
                if k < self.bytes.len() && self.bytes[k].is_ascii_digit() {
                    j = k + 1;
                    while j < self.bytes.len() && self.bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                }
            }
        }
        let text = self.src[start..j].to_string();
        self.col += sat_u32(j - self.i);
        self.i = j;
        let kind = TokenKind::Number(text);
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
}
