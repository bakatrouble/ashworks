// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/pcode/FlasmLexer.java` —
//! the JFlex-generated scanner (`FlasmLexer.java:1`,
//! generated from `lexers/actionscript_pcode.flex`).
//!
//! The generated DFA tables (`FlasmLexer.java:54-509`) are
//! NOT ported; this is a hand-written scanner implementing
//! the `.flex` rules directly (longest match, rule order
//! breaks ties), with the same states, tokens, positions
//! and errors:
//! - `YYINITIAL` (`.flex:138-154`): whitespace skip, label,
//!   instruction name (enters `PARAMETERS`), `}` block end.
//! - `PARAMETERS` (`.flex:156-190`): strings (enter
//!   `STRING`), comma, hex/int/float/double literals, EOL
//!   (back to `YYINITIAL`), comments, `{` block start
//!   (back to `YYINITIAL`), `true`/`false`/`null`/
//!   `undefined`, `register<N>`, `constant<N>`, identifiers.
//! - `STRING` (`.flex:192-223`): closing quote, string
//!   chars, escapes incl. `\xHH`, `\uHHHH` and the
//!   `\{N}` repeat escape; illegal-escape and
//!   unterminated-string errors.
//! - Global fallback `[^]` (skip one char, `.flex:226`)
//!   and `<<EOF>>` (`TYPE_EOF`, `.flex:227`).
//!
//! Documented deviations:
//! - `[:jletter:]`/`[:jletterdigit:]` (`.flex:94-96`,
//!   Java identifier start/part) port as alphabetic/`_`/`$`
//!   start and alphanumeric/`_`/`$` part (currency symbols
//!   other than `$` excluded).
//! - Positions/line counts are per Unicode scalar, not per
//!   UTF-16 code unit (astral characters differ by one).
//! - Java `NumberFormatException` sites reachable only on
//!   overflow of regex-validated digit runs (`Long.
//!   parseLong` for decimal ints, `Integer.parseInt` for
//!   register/constant/repeat counts) panic, as in other
//!   ported Java unchecked-exception sites; the hex case
//!   keeps Java's checked `ActionParseException`.
//! - Lone-surrogate `\uHHHH` escapes (Java `(char)` casts)
//!   become U+FFFD (Rust `String` cannot hold surrogates).
//! - Input is an owned `String` (Java `Reader`); no I/O
//!   errors exist to report.
//!
//! Line/position semantics mirror the generated scanner:
//! `yyline()` is the 1-based line at the start of the most
//! recently returned token (the generated code counts the
//! previous match at the next `yylex` entry,
//! `FlasmLexer.java:856-916`), counting `\r`, `\n`, `\r\n`
//! (once), and the JFlex line terminators `\u000B`, `\u000C`,
//! `\u0085`, `\u2028`, `\u2029`.

use super::action_parse_exception::ActionParseException;
use super::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};

pub(super) mod numbers;
pub(super) mod parameters;
pub(super) mod string_scan;

/// End of file marker (Java `YYEOF`, `FlasmLexer.java:38`).
pub const YYEOF: i32 = -1;
/// Initial lexical state (Java `YYINITIAL`, `:44`).
pub const YYINITIAL: i32 = 0;
/// String lexical state (Java `STRING`, `:45`).
pub const STRING_STATE: i32 = 2;
/// Parameters lexical state (Java `PARAMETERS`, `:46`).
pub const PARAMETERS_STATE: i32 = 4;

/// Flash assembler lexer (Java `FlasmLexer` final class).
#[derive(Debug, Clone)]
pub struct FlasmLexer {
    /// Input as chars (Java `zzReader`/`zzBuffer`).
    input: Vec<char>,
    /// Next unconsumed index (Java `zzCurrentPos`).
    pos: usize,
    /// Current lexical state (Java `zzLexicalState`).
    state: i32,
    /// Line terminators consumed so far, 0-based count
    /// (Java `yyline` field, updated eagerly here; see the
    /// module doc for the equivalence).
    line0: i64,
    /// Previous consumed char was `\r` (pending pairing
    /// with a following `\n`, Java `zzR`).
    cr_pending: bool,
    /// `line0` at the start of the last returned token.
    token_line0: i64,
    /// Char index at the start of the last returned token.
    token_start: usize,
    /// String literal accumulator (Java `string`,
    /// `FlasmLexer.java:570`).
    string_buf: String,
    /// Repeat count for string escapes (Java `repeatNum`,
    /// `:572`).
    repeat_num: i32,
    /// Char index of the opening quote (Java
    /// `stringStartPos`, `:574`).
    string_start_pos: i32,
    /// Pushed-back symbols (Java `pushedBack` stack, `:592`).
    pushed_back: Vec<ASMParsedSymbol>,
    /// Last lexed symbol (Java package-private `last`,
    /// `:599`).
    last: Option<ASMParsedSymbol>,
}

impl Default for FlasmLexer {
    fn default() -> Self {
        Self::new()
    }
}

impl FlasmLexer {
    /// Creates an empty lexer (Java `()` constructor,
    /// `FlasmLexer.java:580-582`; `yyreset` assigns input
    /// later). Lexing empty input yields `TYPE_EOF`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            input: Vec::new(),
            pos: 0,
            state: YYINITIAL,
            line0: 0,
            cr_pending: false,
            token_line0: 0,
            token_start: 0,
            string_buf: String::new(),
            repeat_num: 1,
            string_start_pos: -1,
            pushed_back: Vec::new(),
            last: None,
        }
    }

    /// Creates a lexer over `input` (Java `(Reader)`
    /// constructor, `FlasmLexer.java:617-619`).
    #[must_use]
    pub fn with_input(input: &str) -> Self {
        let mut lexer = Self::new();
        lexer.input = input.chars().collect();
        lexer
    }

    /// Resets the scanner to a new input (Java
    /// `yyreset`, `FlasmLexer.java:726-738`): scanner
    /// position/line/state reset; the user-code fields
    /// (`pushedBack`, `last`, string buffer) are NOT
    /// cleared, as upstream.
    pub fn yyreset(&mut self, input: &str) {
        self.input = input.chars().collect();
        self.pos = 0;
        self.line0 = 0;
        self.cr_pending = false;
        self.token_line0 = 0;
        self.token_start = 0;
        self.state = YYINITIAL;
    }

    /// Current lexical state (Java `yystate`, `:744-746`).
    #[must_use]
    pub const fn yystate(&self) -> i32 {
        self.state
    }

    /// Enters a lexical state (Java `yybegin`, `:754-756`).
    pub fn yybegin(&mut self, new_state: i32) {
        self.state = new_state;
    }

    /// Char offset of the last matched token start (Java
    /// `yychar()`, `:584-586`).
    #[must_use]
    pub fn yychar(&self) -> i32 {
        i32::try_from(self.token_start).unwrap_or(i32::MAX)
    }

    /// 1-based line of the last matched token start (Java
    /// `yyline()`, `:588-590`).
    #[must_use]
    pub fn yyline(&self) -> i64 {
        self.token_line0 + 1
    }

    /// Last lexed symbol (Java `last` field, `:599`).
    #[must_use]
    pub fn last(&self) -> Option<&ASMParsedSymbol> {
        self.last.as_ref()
    }

    /// Pushes a symbol back (Java `pushback`, `:594-597`):
    /// the next `lex` returns it; `last` clears.
    pub fn pushback(&mut self, symb: ASMParsedSymbol) {
        self.pushed_back.push(symb);
        self.last = None;
    }

    /// Lexes the next symbol (Java `lex`, `:600-608`):
    /// pushed-back symbols first, else a fresh scan.
    pub fn lex(&mut self) -> Result<ASMParsedSymbol, ActionParseException> {
        if let Some(symb) = self.pushed_back.pop() {
            self.last = Some(symb.clone());
            return Ok(symb);
        }
        let ret = self.yylex()?;
        self.last = Some(ret.clone());
        Ok(ret)
    }

    /// Scans the next token (Java generated `yylex`,
    /// `:841-1142`): loops over skip/string-char matches
    /// until a token is produced.
    pub fn yylex(&mut self) -> Result<ASMParsedSymbol, ActionParseException> {
        loop {
            let token = match self.state {
                STRING_STATE => self.scan_string()?,
                PARAMETERS_STATE => self.scan_parameters()?,
                _ => self.scan_initial(),
            };
            if let Some((symbol, start, start_line0)) = token {
                self.token_start = start;
                self.token_line0 = start_line0;
                return Ok(symbol);
            }
        }
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.input.get(self.pos + offset).copied()
    }

    /// Eager line tracking for one consumed char (Java
    /// counting loop, `FlasmLexer.java:869-895`).
    fn bump(&mut self, c: char) {
        match c {
            '\r' => {
                self.line0 += 1;
                self.cr_pending = true;
            }
            '\n' => {
                if self.cr_pending {
                    self.cr_pending = false;
                } else {
                    self.line0 += 1;
                }
            }
            '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}' => {
                self.line0 += 1;
                self.cr_pending = false;
            }
            _ => {
                self.cr_pending = false;
            }
        }
    }

    fn consume(&mut self, count: usize) {
        for _ in 0..count {
            if let Some(c) = self.input.get(self.pos).copied() {
                self.bump(c);
                self.pos += 1;
            }
        }
    }

    fn text_range(&self, start: usize, end: usize) -> String {
        self.input[start..end].iter().collect()
    }

    fn eof_token(start: usize, start_line0: i64) -> Token {
        (
            ASMParsedSymbol::new_bare(
                i32::try_from(start).unwrap_or(i32::MAX),
                ASMParsedSymbol::TYPE_EOF,
            ),
            start,
            start_line0,
        )
    }

    /// `YYINITIAL` rules (`.flex:138-154` plus the global
    /// fallback/EOF rules).
    fn scan_initial(&mut self) -> Option<Token> {
        let start = self.pos;
        let start_line0 = self.line0;
        let Some(c) = self.peek_at(0) else {
            return Some(Self::eof_token(start, start_line0));
        };
        if c == ' ' || c == '\t' || c == '\u{000C}' {
            // {WhiteSpace} [ \t\f]+ skip (.flex:142)
            let mut count = 0;
            while matches!(self.peek_at(count), Some(' ' | '\t' | '\u{000C}')) {
                count += 1;
            }
            self.consume(count);
            return None;
        }
        if c == '}' {
            // {EndOfBlock} (.flex:153)
            self.consume(1);
            return Some((
                ASMParsedSymbol::new_bare(
                    i32::try_from(start).unwrap_or(i32::MAX),
                    ASMParsedSymbol::TYPE_BLOCK_END,
                ),
                start,
                start_line0,
            ));
        }
        if is_jletter_start(c) {
            let ident_end = self.scan_identifier_end(start);
            if self.input.get(ident_end) == Some(&':') {
                // {Label} (.flex:144-147)
                let text = self.text_range(start, ident_end + 1);
                let name = text[..text.len() - 1].to_string();
                self.consume(ident_end + 1 - start);
                return Some((
                    ASMParsedSymbol::new(
                        i32::try_from(start).unwrap_or(i32::MAX),
                        ASMParsedSymbol::TYPE_LABEL,
                        AsmSymbolValue::Str(name),
                    ),
                    start,
                    start_line0,
                ));
            }
            // {InstructionName} (.flex:150-152)
            let name = self.text_range(start, ident_end);
            self.consume(ident_end - start);
            self.state = PARAMETERS_STATE;
            return Some((
                ASMParsedSymbol::new(
                    i32::try_from(start).unwrap_or(i32::MAX),
                    ASMParsedSymbol::TYPE_INSTRUCTION_NAME,
                    AsmSymbolValue::Str(name),
                ),
                start,
                start_line0,
            ));
        }
        // Error fallback [^] (.flex:226)
        self.consume(1);
        None
    }

    fn scan_identifier_end(&self, start: usize) -> usize {
        let mut end = start + 1;
        while let Some(c) = self.input.get(end).copied() {
            if !is_jletter_digit_char(c) {
                break;
            }
            end += 1;
        }
        end
    }
}

/// A scanned token with its match start (char index and
/// 0-based line count) for `yychar`/`yyline` reporting.
pub(super) type Token = (ASMParsedSymbol, usize, i64);

pub(super) fn bare(start: usize, typ: i32) -> ASMParsedSymbol {
    ASMParsedSymbol::new_bare(i32::try_from(start).unwrap_or(i32::MAX), typ)
}

/// `[:jletter:]` start (`.flex:94`): Java identifier start
/// approximated as alphabetic/`_`/`$` (see module doc).
pub(super) fn is_jletter_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

/// `[:jletterdigit:]` part (`.flex:94`).
pub(super) fn is_jletter_digit_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}
