// SPDX-License-Identifier: LGPL-3.0-or-later
//! Hand port of the JFlex-generated
//! `com.jpexs.decompiler.flash.importers.amf.AmfLexer`
//! from its specification
//! `ffdec_lib/lexers/amf.flex` (the generated DFA tables are
//! not reproduced; tokenization follows the flex rules with
//! longest-match semantics).
//!
//! Preserved quirks: `yyline()` is 1-based; newlines inside
//! comments do not advance the line counter (only the
//! `LineTerminator` rule and the STRING-state abort do);
//! unknown characters are silently skipped (the `[^]`
//! fallback); illegal string escapes keep only the backslash.

pub mod numbers;
pub mod strings;

use super::parsed_symbol::{ParsedSymbol, ParsedSymbolValue};
use super::symbol_group::SymbolGroup;
use super::symbol_type::SymbolType;
use numbers::{match_dec_integer, match_double_literal, match_hex_integer, match_octal_integer};

/// AMF text scanner (Java `AmfLexer`).
#[derive(Debug, Clone)]
pub struct AmfLexer {
    chars: Vec<char>,
    pos: usize,
    line: i64,
    pushed_back: Vec<ParsedSymbol>,
}

impl AmfLexer {
    /// Constructs over input text (Java generated
    /// `(Reader)` constructor).
    #[must_use]
    pub fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            line: 0,
            pushed_back: Vec::new(),
        }
    }

    /// Current 1-based line (Java `yyline()`).
    #[must_use]
    pub const fn yyline(&self) -> i64 {
        self.line + 1
    }

    /// Pushes a symbol back (Java `pushback`).
    pub fn pushback(&mut self, symbol: ParsedSymbol) {
        self.pushed_back.push(symbol);
    }

    /// Next symbol (Java `lex`).
    pub fn lex(&mut self) -> ParsedSymbol {
        if let Some(symbol) = self.pushed_back.pop() {
            return symbol;
        }
        loop {
            match self.scan_token() {
                Some(symbol) => return symbol,
                None => {
                    if self.pos >= self.chars.len() {
                        return ParsedSymbol::new(SymbolGroup::Eof, SymbolType::Eof);
                    }
                }
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    /// Skips whitespace/newlines/comments; returns false at EOF.
    fn skip_trivia(&mut self) -> bool {
        loop {
            let Some(ch) = self.peek() else {
                return false;
            };
            match ch {
                ' ' | '\t' | '\u{000C}' => {
                    self.pos += 1;
                }
                '\r' => {
                    // LineTerminator \r\n or \r: counts one line.
                    self.pos += 1;
                    if self.peek() == Some('\n') {
                        self.pos += 1;
                    }
                    self.line += 1;
                }
                '\n' => {
                    self.pos += 1;
                    self.line += 1;
                }
                '/' if self.peek_at(1) == Some('*') => {
                    self.skip_block_comment();
                }
                '/' if self.peek_at(1) == Some('/') => {
                    self.skip_line_comment();
                }
                _ => return true,
            }
        }
    }

    fn skip_block_comment(&mut self) {
        // Java: "/*" [^*] ~"*/" | "/*" "*"+ "/"
        self.pos += 2;
        if self.peek() == Some('*') {
            // "*"+ "/" alternative also ends at first "*/".
            while self.peek() == Some('*') {
                self.pos += 1;
            }
            if self.peek() == Some('/') {
                self.pos += 1;
            }
            return;
        }
        if self.bump().is_none() {
            return;
        }
        loop {
            match (self.peek(), self.peek_at(1)) {
                (Some('*'), Some('/')) => {
                    self.pos += 2;
                    return;
                }
                (Some(_), _) => {
                    self.pos += 1;
                }
                (None, _) => return,
            }
        }
    }

    fn skip_line_comment(&mut self) {
        // Java: "//" InputCharacter* LineTerminator? — the
        // terminator is consumed without a line increment.
        self.pos += 2;
        while let Some(ch) = self.peek() {
            if ch == '\r' || ch == '\n' {
                if ch == '\r' && self.peek_at(1) == Some('\n') {
                    self.pos += 1;
                }
                self.pos += 1;
                return;
            }
            self.pos += 1;
        }
    }

    fn scan_token(&mut self) -> Option<ParsedSymbol> {
        if !self.skip_trivia() {
            return None;
        }
        let start = self.pos;
        let ch = self.peek()?;
        let symbol = match ch {
            '"' => {
                self.pos += 1;
                return self.scan_string();
            }
            '{' | '}' | '[' | ']' | ',' | ':' => {
                self.pos += 1;
                let (group, ty) = operator(ch);
                ParsedSymbol::with_value(group, ty, ParsedSymbolValue::Text(ch.to_string()))
            }
            '#' if self.peek_at(1).is_some_and(is_jletter_start) => {
                self.pos += 1;
                let ident = self.scan_identifier_text();
                ParsedSymbol::with_value(
                    SymbolGroup::Identifier,
                    SymbolType::Reference,
                    ParsedSymbolValue::Text(ident),
                )
            }
            _ if is_jletter_start(ch) => {
                let ident = self.scan_identifier_text();
                return Some(keyword_or_identifier(&ident));
            }
            _ => {
                if let Some(symbol) = self.scan_number(start) {
                    return Some(symbol);
                }
                // JFlex [^] fallback: ignore the character.
                self.pos += 1;
                return None;
            }
        };
        Some(symbol)
    }

    fn scan_identifier_text(&mut self) -> String {
        let mut text = String::new();
        while let Some(ch) = self.peek() {
            if is_jletter_digit_char(ch) {
                text.push(ch);
                self.pos += 1;
            } else {
                break;
            }
        }
        text
    }

    // a literal that matches a kind's shape
    // but overflows its parse (Java Long.parseLong
    // throws) simply does not contend for that kind;
    // the longest-match over the remaining kinds wins.
    fn scan_number(&mut self, start: usize) -> Option<ParsedSymbol> {
        // Longest-match among Dec/Hex/Oct/Double literals
        // (amf.flex rule order breaks ties: Dec, Hex, Oct, Double).
        let rest: String = self.chars[start..].iter().collect();
        let mut best: Option<(usize, u8, ParsedSymbol)> = None;
        let consider = |len: usize,
                        priority: u8,
                        symbol: ParsedSymbol,
                        best: &mut Option<(usize, u8, ParsedSymbol)>| {
            if len == 0 {
                return;
            }
            let better = match best {
                None => true,
                Some((best_len, best_priority, _)) => {
                    len > *best_len || (len == *best_len && priority < *best_priority)
                }
            };
            if better {
                *best = Some((len, priority, symbol));
            }
        };
        if let Some(len) = match_dec_integer(&rest) {
            let text: String = rest.chars().take(len).collect();
            if let Ok(value) = text.parse::<i64>() {
                consider(
                    len,
                    0,
                    ParsedSymbol::with_value(
                        SymbolGroup::Integer,
                        SymbolType::Integer,
                        ParsedSymbolValue::Int(value),
                    ),
                    &mut best,
                );
            }
        }
        if let Some(len) = match_hex_integer(&rest) {
            let text: String = rest.chars().take(len).collect();
            if let Ok(value) = i64::from_str_radix(&text[2..], 16) {
                consider(
                    len,
                    1,
                    ParsedSymbol::with_value(
                        SymbolGroup::Integer,
                        SymbolType::Integer,
                        ParsedSymbolValue::Int(value),
                    ),
                    &mut best,
                );
            }
        }
        if let Some(len) = match_octal_integer(&rest) {
            let text: String = rest.chars().take(len).collect();
            if let Ok(value) = i64::from_str_radix(&text, 8) {
                consider(
                    len,
                    2,
                    ParsedSymbol::with_value(
                        SymbolGroup::Integer,
                        SymbolType::Integer,
                        ParsedSymbolValue::Int(value),
                    ),
                    &mut best,
                );
            }
        }
        if let Some(len) = match_double_literal(&rest) {
            let text: String = rest.chars().take(len).collect();
            if let Ok(value) = text.parse::<f64>() {
                consider(
                    len,
                    3,
                    ParsedSymbol::with_value(
                        SymbolGroup::Double,
                        SymbolType::Double,
                        ParsedSymbolValue::Double(value),
                    ),
                    &mut best,
                );
            }
        }
        let (len, _, symbol) = best?;
        self.pos = start + len;
        Some(symbol)
    }
}

fn operator(ch: char) -> (SymbolGroup, SymbolType) {
    let ty = match ch {
        '{' => SymbolType::CurlyOpen,
        '}' => SymbolType::CurlyClose,
        '[' => SymbolType::BracketOpen,
        ']' => SymbolType::BracketClose,
        ',' => SymbolType::Comma,
        _ => SymbolType::Colon,
    };
    (SymbolGroup::Operator, ty)
}

fn keyword_or_identifier(ident: &str) -> ParsedSymbol {
    let (group, ty) = match ident {
        "null" => (SymbolGroup::GlobalConst, SymbolType::Null),
        "undefined" => (SymbolGroup::GlobalConst, SymbolType::Undefined),
        "false" => (SymbolGroup::Keyword, SymbolType::False),
        "true" => (SymbolGroup::Keyword, SymbolType::True),
        "unknown" => (SymbolGroup::Unknown, SymbolType::Unknown),
        _ => (SymbolGroup::Identifier, SymbolType::Identifier),
    };
    ParsedSymbol::with_value(group, ty, ParsedSymbolValue::Text(ident.to_string()))
}

/// `[:jletter:]` approximation (Java letter, `_`, `$`).
fn is_jletter_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_' || ch == '$'
}

/// `[:jletterdigit:]` approximation.
fn is_jletter_digit_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}
