// SPDX-License-Identifier: LGPL-3.0-or-later
//! STRING-state scanning of the AMF lexer port (split from
//! `amf_lexer/mod.rs` for the 400-line layout limit).

use super::super::parsed_symbol::{ParsedSymbol, ParsedSymbolValue};
use super::super::symbol_group::SymbolGroup;
use super::super::symbol_type::SymbolType;
use super::AmfLexer;

impl AmfLexer {
    pub(super) fn scan_string(&mut self) -> Option<ParsedSymbol> {
        let mut text = String::new();
        loop {
            let ch = self.peek()?;
            match ch {
                '"' => {
                    self.pos += 1;
                    return Some(ParsedSymbol::with_value(
                        SymbolGroup::String,
                        SymbolType::String,
                        ParsedSymbolValue::Text(text),
                    ));
                }
                '\r' | '\n' => {
                    // String aborted (Java STRING LineTerminator
                    // rule): back to INITIAL, no token.
                    if ch == '\r' && self.peek_at(1) == Some('\n') {
                        self.pos += 1;
                    }
                    self.pos += 1;
                    self.line += 1;
                    return None;
                }
                '\\' => {
                    self.pos += 1;
                    self.scan_escape(&mut text);
                }
                _ => {
                    text.push(ch);
                    self.pos += 1;
                }
            }
        }
    }

    fn scan_escape(&mut self, text: &mut String) {
        let Some(ch) = self.peek() else {
            text.push('\\');
            return;
        };
        match ch {
            'b' => {
                text.push('\u{0008}');
                self.pos += 1;
            }
            't' => {
                text.push('\t');
                self.pos += 1;
            }
            'n' => {
                text.push('\n');
                self.pos += 1;
            }
            'f' => {
                text.push('\u{000C}');
                self.pos += 1;
            }
            'r' => {
                text.push('\r');
                self.pos += 1;
            }
            '"' => {
                text.push('"');
                self.pos += 1;
            }
            '\'' => {
                text.push('\'');
                self.pos += 1;
            }
            '\\' => {
                text.push('\\');
                self.pos += 1;
            }
            'x' => {
                let hex: String = (0..2).filter_map(|i| self.peek_at(1 + i)).collect();
                if hex.len() == 2 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    let value = u32::from_str_radix(&hex, 16).unwrap_or(0);
                    text.push(char::from_u32(value).unwrap_or('\0'));
                    self.pos += 3;
                } else {
                    // Illegal escape: backslash kept, char re-scanned.
                    text.push('\\');
                }
            }
            'u' => {
                let hex: String = (0..4).filter_map(|i| self.peek_at(1 + i)).collect();
                if hex.len() == 4 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    let value = u32::from_str_radix(&hex, 16).unwrap_or(0);
                    text.push(char::from_u32(value).unwrap_or('\0'));
                    self.pos += 5;
                } else {
                    text.push('\\');
                }
            }
            '0'..='7' => {
                let oct: String = (0..3).filter_map(|i| self.peek_at(i)).collect();
                if oct.len() == 3 && oct.chars().all(|c| ('0'..='7').contains(&c)) {
                    let value = u32::from_str_radix(&oct, 8).unwrap_or(0);
                    text.push(char::from_u32(value).unwrap_or('\0'));
                    self.pos += 3;
                } else {
                    text.push('\\');
                }
            }
            _ => {
                // Illegal escape sequence: keep backslash only.
                text.push('\\');
                self.pos += 1;
            }
        }
    }
}
