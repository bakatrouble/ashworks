// SPDX-License-Identifier: LGPL-3.0-or-later
//! `PARAMETERS`-state scanning for the pcode lexer
//! (split of `flasm_lexer` for the <400-line layout gate;
//! `.flex:156-190` rules; see `super` module doc).

use crate::flash::action::swf4::push::{ConstantIndex, RegisterNumber};

use super::super::action_parse_exception::ActionParseException;
use super::super::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
use super::numbers::{
    WordKind, float_lit_len, hex_len, int_len, parse_java_int, parse_java_long,
    positive_number_len, starts_with,
};
use super::{FlasmLexer, STRING_STATE, Token, YYINITIAL, bare, is_jletter_start};

impl FlasmLexer {
    /// `PARAMETERS` rules (`.flex:156-190`).
    pub(super) fn scan_parameters(&mut self) -> Result<Option<Token>, ActionParseException> {
        let start = self.pos;
        let start_line0 = self.line0;
        let Some(c) = self.peek_at(0) else {
            return Ok(Some(Self::eof_token(start, start_line0)));
        };
        match c {
            '"' => {
                // (.flex:158-162)
                self.string_start_pos = i32::try_from(start).unwrap_or(i32::MAX);
                self.consume(1);
                self.string_buf.clear();
                self.state = STRING_STATE;
                Ok(None)
            }
            ',' => {
                self.consume(1);
                Ok(Some((
                    bare(start, ASMParsedSymbol::TYPE_COMMA),
                    start,
                    start_line0,
                )))
            }
            '{' => {
                // {StartOfBlock} (.flex:179)
                self.consume(1);
                self.state = YYINITIAL;
                Ok(Some((
                    bare(start, ASMParsedSymbol::TYPE_BLOCK_START),
                    start,
                    start_line0,
                )))
            }
            ';' => {
                // {Comment} (.flex:178): to end of line, terminator excluded.
                let mut end = start + 1;
                while let Some(ch) = self.input.get(end).copied() {
                    if ch == '\r' || ch == '\n' {
                        break;
                    }
                    end += 1;
                }
                let text = self.text_range(start, end);
                let value = text[1..].to_string();
                self.consume(end - start);
                Ok(Some((
                    ASMParsedSymbol::new(
                        i32::try_from(start).unwrap_or(i32::MAX),
                        ASMParsedSymbol::TYPE_COMMENT,
                        AsmSymbolValue::Str(value),
                    ),
                    start,
                    start_line0,
                )))
            }
            '\r' | '\n' => {
                // {LineTerminator} (.flex:177, definition :84)
                let count = if c == '\r' && self.peek_at(1) == Some('\n') {
                    2
                } else {
                    1
                };
                self.consume(count);
                self.state = YYINITIAL;
                Ok(Some((
                    bare(start, ASMParsedSymbol::TYPE_EOL),
                    start,
                    start_line0,
                )))
            }
            _ => {
                if let Some(token) = self.scan_parameters_word(start, start_line0)? {
                    return Ok(Some(token));
                }
                // Error fallback [^] (.flex:226)
                self.consume(1);
                Ok(None)
            }
        }
    }

    /// Longest-match resolution over the word/number rules
    /// of `PARAMETERS` (`.flex:169-176,180-188`): candidates
    /// compete by match length, then by rule order.
    pub(super) fn scan_parameters_word(
        &mut self,
        start: usize,
        start_line0: i64,
    ) -> Result<Option<Token>, ActionParseException> {
        let input = &self.input[start..];
        let mut best: Option<(usize, u8, WordKind)> = None;
        let mut consider = |len: usize, order: u8, kind: WordKind| {
            let replace = match &best {
                None => true,
                Some((best_len, best_order, _)) => {
                    len > *best_len || (len == *best_len && order < *best_order)
                }
            };
            if replace {
                best = Some((len, order, kind));
            }
        };
        if let Some(len) = hex_len(input) {
            consider(len, 0, WordKind::Hex);
        }
        if let Some(len) = int_len(input) {
            consider(len, 1, WordKind::Int);
        }
        if let Some(len) = float_lit_len(input) {
            if input.get(len) == Some(&'f') {
                consider(len + 1, 2, WordKind::FloatF);
            }
            consider(len, 3, WordKind::Double);
        }
        for (word, order, kind) in [
            ("true", 4u8, WordKind::True),
            ("false", 5u8, WordKind::False),
            ("null", 6u8, WordKind::Null),
            ("undefined", 7u8, WordKind::Undefined),
        ] {
            if starts_with(input, word) {
                consider(word.len(), order, kind);
            }
        }
        if starts_with(input, "register")
            && let Some(num_len) = positive_number_len(&input[8..])
        {
            consider(8 + num_len, 8, WordKind::Register);
        }
        if starts_with(input, "constant")
            && let Some(num_len) = positive_number_len(&input[8..])
        {
            consider(8 + num_len, 9, WordKind::Constant);
        }
        if is_jletter_start(input[0]) {
            let end = self.scan_identifier_end(start);
            consider(end - start, 10, WordKind::Identifier);
        }
        let Some((len, _, kind)) = best else {
            return Ok(None);
        };
        let text = self.text_range(start, start + len);
        let line = start_line0 + 1;
        let value = match kind {
            WordKind::Hex => {
                // .flex:169-173
                let parsed = i64::from_str_radix(&text[2..], 16).map_err(|_| {
                    ActionParseException::new("Hexadecimal integer is too large", line)
                })?;
                AsmSymbolValue::Integer(parsed)
            }
            // FLEX-240: overflow -> checked parse error
            // (same channel as the hex branch above).
            WordKind::Int => AsmSymbolValue::Integer(
                parse_java_long(&text)
                    .map_err(|_| ActionParseException::new("Integer is too large", line))?,
            ),
            WordKind::FloatF => {
                let body = &text[..text.len() - 1];
                AsmSymbolValue::Float(body.parse::<f32>().unwrap_or(f32::NAN))
            }
            WordKind::Double => AsmSymbolValue::Double(text.parse::<f64>().unwrap_or(f64::NAN)),
            WordKind::True => AsmSymbolValue::Bool(true),
            WordKind::False => AsmSymbolValue::Bool(false),
            WordKind::Null => AsmSymbolValue::Null,
            WordKind::Undefined => AsmSymbolValue::Undefined,
            WordKind::Register => AsmSymbolValue::Register(RegisterNumber::new(
                parse_java_int(&text[8..])
                    .map_err(|_| ActionParseException::new("Register number is too large", line))?,
            )),
            WordKind::Constant => AsmSymbolValue::Constant(ConstantIndex::new(
                parse_java_int(&text[8..])
                    .map_err(|_| ActionParseException::new("Constant index is too large", line))?,
            )),
            WordKind::Identifier => AsmSymbolValue::Str(text.clone()),
        };
        let typ = match kind {
            WordKind::Hex | WordKind::Int => ASMParsedSymbol::TYPE_INTEGER,
            WordKind::FloatF => ASMParsedSymbol::TYPE_FLOAT,
            WordKind::Double => ASMParsedSymbol::TYPE_DOUBLE,
            WordKind::True | WordKind::False => ASMParsedSymbol::TYPE_BOOLEAN,
            WordKind::Null => ASMParsedSymbol::TYPE_NULL,
            WordKind::Undefined => ASMParsedSymbol::TYPE_UNDEFINED,
            WordKind::Register => ASMParsedSymbol::TYPE_REGISTER,
            WordKind::Constant => ASMParsedSymbol::TYPE_CONSTANT,
            WordKind::Identifier => ASMParsedSymbol::TYPE_IDENTIFIER,
        };
        self.consume(len);
        Ok(Some((
            ASMParsedSymbol::new(i32::try_from(start).unwrap_or(i32::MAX), typ, value),
            start,
            start_line0,
        )))
    }
}
