// SPDX-License-Identifier: LGPL-3.0-or-later
//! `STRING`-state scanning for the pcode lexer (split of
//! `flasm_lexer` for the <400-line layout limit;
//! `.flex:192-223` rules; see `super` module doc).

use super::super::action_parse_exception::ActionParseException;
use super::super::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
use super::numbers::{parse_java_int, positive_number_len};
use super::{FlasmLexer, PARAMETERS_STATE, Token};

impl FlasmLexer {
    /// `STRING` rules (`.flex:192-223`). Returns a token
    /// only on the closing quote (or EOF); string chars and
    /// escapes accumulate into the buffer.
    pub(super) fn scan_string(&mut self) -> Result<Option<Token>, ActionParseException> {
        let start = self.pos;
        let start_line0 = self.line0;
        let Some(c) = self.peek_at(0) else {
            return Ok(Some(Self::eof_token(start, start_line0)));
        };
        if c == '"' {
            // (.flex:193-198)
            self.consume(1);
            self.state = PARAMETERS_STATE;
            self.repeat_num = 1;
            let value = std::mem::take(&mut self.string_buf);
            return Ok(Some((
                ASMParsedSymbol::new(
                    self.string_start_pos,
                    ASMParsedSymbol::TYPE_STRING,
                    AsmSymbolValue::Str(value),
                ),
                start,
                start_line0,
            )));
        }
        if c == '\r' || c == '\n' {
            // {LineTerminator} error (.flex:221): Java passes
            // yyline field + 1 = the 1-based line here.
            self.repeat_num = 1;
            return Err(ActionParseException::new(
                "Unterminated string at end of line",
                start_line0 + 1,
            ));
        }
        if c == '\\' {
            return self.scan_string_escape(start, start_line0);
        }
        // {StringCharacter} (.flex:200)
        self.consume(1);
        let repeated: String =
            std::iter::repeat_n(c, usize::try_from(self.repeat_num.max(0)).unwrap_or(0)).collect();
        self.string_buf.push_str(&repeated);
        self.repeat_num = 1;
        Ok(None)
    }

    fn scan_string_escape(
        &mut self,
        start: usize,
        start_line0: i64,
    ) -> Result<Option<Token>, ActionParseException> {
        let next = self.peek_at(1);
        let append_char = |lexer: &mut Self, ch: char, count: usize| {
            lexer.consume(count);
            let repeated: String =
                std::iter::repeat_n(ch, usize::try_from(lexer.repeat_num.max(0)).unwrap_or(0))
                    .collect();
            lexer.string_buf.push_str(&repeated);
            lexer.repeat_num = 1;
        };
        match next {
            Some('"') => append_char(self, '"', 2),
            Some('\\') => append_char(self, '\\', 2),
            Some('b') => append_char(self, '\u{0008}', 2),
            Some('t') => append_char(self, '\t', 2),
            Some('n') => append_char(self, '\n', 2),
            Some('f') => append_char(self, '\u{000C}', 2),
            Some('\u{00A7}') => append_char(self, '\u{00A7}', 2),
            Some('r') => append_char(self, '\r', 2),
            Some('\'') => append_char(self, '\'', 2),
            Some('x') if self.hex_digits_at(start + 2, 2) => {
                // \x{HexDigit}{2} (.flex:212-213)
                let digits = self.text_range(start + 2, start + 4);
                let value = u32::from_str_radix(&digits, 16).unwrap_or(0);
                let ch = char::from_u32(value).unwrap_or('\u{FFFD}');
                append_char(self, ch, 4);
            }
            Some('u') if self.hex_digits_at(start + 2, 4) => {
                // \u{HexDigit}{4} (.flex:214-215)
                let digits = self.text_range(start + 2, start + 6);
                let value = u32::from_str_radix(&digits, 16).unwrap_or(0);
                let ch = char::from_u32(value).unwrap_or('\u{FFFD}');
                append_char(self, ch, 6);
            }
            Some('{') => {
                // \\\{{PositiveNumberLiteral}\} (.flex:216)
                if let Some((num_len, _)) = self.repeat_escape_at(start) {
                    let digits = self.text_range(start + 2, start + 2 + num_len);
                    self.consume(2 + num_len + 1);
                    self.repeat_num = parse_java_int(&digits).map_err(|_| {
                        ActionParseException::new("Repeat count is too large", start_line0 + 1)
                    })?;
                    return Ok(None);
                }
                return Err(self.illegal_escape(start, start_line0, "\\{"));
            }
            Some('\r' | '\n') => {
                // Backslash before a line terminator matches
                // no escape rule; the global fallback skips
                // the backslash alone (.flex:226), then the
                // terminator errors as unterminated.
                self.consume(1);
                return Ok(None);
            }
            Some(other) => {
                let text = format!("\\{other}");
                return Err(self.illegal_escape(start, start_line0, &text));
            }
            None => {
                // Lone trailing backslash: fallback skip,
                // then EOF (<<EOF>> rule).
                self.consume(1);
                return Ok(None);
            }
        }
        Ok(None)
    }

    fn illegal_escape(
        &mut self,
        _start: usize,
        start_line0: i64,
        text: &str,
    ) -> ActionParseException {
        // \. error (.flex:220): Java passes yyline field + 1.
        self.repeat_num = 1;
        ActionParseException::new(
            format!("Illegal escape sequence \"{text}\""),
            start_line0 + 1,
        )
    }

    fn hex_digits_at(&self, start: usize, count: usize) -> bool {
        (0..count).all(|i| {
            self.input
                .get(start + i)
                .is_some_and(char::is_ascii_hexdigit)
        })
    }

    /// `\{PositiveNumberLiteral}` at `start` (the backslash):
    /// returns (digit count, total length incl. braces).
    fn repeat_escape_at(&self, start: usize) -> Option<(usize, usize)> {
        let num_len = positive_number_len(&self.input[start + 2..])?;
        if self.input.get(start + 2 + num_len) == Some(&'}') {
            Some((num_len, 2 + num_len + 1))
        } else {
            None
        }
    }
}
