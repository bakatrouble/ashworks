//! Single-pass scanner state (mirrors `Scanner` instance fields).

use super::regex::{classify, scan_regex, PrevClass};
use super::token::{
    is_ident_part, is_ident_start, keyword, lex_error, push_token, sat_u32, LexError, Span, Token,
    TokenKind,
};
use super::xml::{scan_xml_with_recovery, XmlProbe};

/// Byte cursor plus line/column state threaded through the scan helpers.
pub(crate) struct Cursor<'a> {
    pub(crate) src: &'a str,
    pub(crate) bytes: &'a [u8],
    pub(crate) out: Vec<Token>,
    pub(crate) i: usize,
    pub(crate) line: u32,
    pub(crate) col: u32,
    pub(crate) newline_before: bool,
    pub(crate) prev: PrevClass,
    /// When set, string scanning mirrors `Scanner` recovery instead of
    /// bailing: an unterminated string still yields a `Str` token after
    /// skipping to the next `'` or EOF (`skiperror` for the
    /// line-terminator cases). `run` leaves this off.
    pub(crate) recover: bool,
    /// Lexical errors collected while `recover` is set (in scan order).
    pub(crate) deferred: Vec<LexError>,
}

impl<'a> Cursor<'a> {
    /// Start scanning `src` from its first byte.
    pub(crate) fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            out: Vec::new(),
            i: 0,
            line: 1,
            col: 1,
            newline_before: false,
            prev: PrevClass::Start,
            recover: false,
            deferred: Vec::new(),
        }
    }

    /// Run the scan loop to the end of input plus the trailing `Eof` token.
    pub(crate) fn run(mut self) -> Result<Vec<Token>, LexError> {
        while self.i < self.bytes.len() {
            self.step()?;
        }
        Ok(self.finish())
    }

    /// Tokenize with recovery: every lexical error is collected, the
    /// offending char skipped, and scanning continues (mirrors the reference,
    /// which reports all errors). String line-terminator errors additionally
    /// mirror `Scanner.skiperror`: the string still yields a token after
    /// skipping to the next `'` or EOF, so the parser sees the same shape
    /// (e.g. `var s:String = <STRING>` then EOS) instead of swallowing the
    /// rest of the line into nothing.
    pub(crate) fn run_all(mut self) -> (Vec<Token>, Vec<LexError>) {
        self.recover = true;
        while self.i < self.bytes.len() {
            if let Err(error) = self.step() {
                self.deferred.push(error);
                self.skip_one();
            }
        }
        let errors = std::mem::take(&mut self.deferred);
        (self.finish(), errors)
    }

    /// Skip exactly one char (never splits UTF-8), keeping line/column
    /// roughly right for the diagnostics after a recovered error.
    fn skip_one(&mut self) {
        if let Some(ch) = self.src.get(self.i..).and_then(|rest| rest.chars().next()) {
            self.i += ch.len_utf8();
            if ch == '\n' {
                self.line += 1;
                self.col = 1;
                self.newline_before = true;
            } else {
                self.col += 1;
            }
        }
    }

    /// One scan-loop iteration (trivia plus one token).
    fn step(&mut self) -> Result<(), LexError> {
        if self.skip_trivia()? {
            return Ok(());
        }
        // Decoded by chars: `bytes[i] as char` splits multi-byte
        // UTF-8 (e.g. `caf\u{e9}`) into U+0080..U+00FF lookalikes.
        let c = self
            .src
            .get(self.i..)
            .and_then(|rest| rest.chars().next())
            .unwrap_or('\0');
        if c == '"' || c == '\'' {
            self.scan_string()?;
        } else if c.is_ascii_digit()
            || (c == '.' && self.bytes.get(self.i + 1).is_some_and(u8::is_ascii_digit))
        {
            self.scan_number()?;
        } else if is_ident_start(c) {
            self.scan_ident();
        } else if c == '/' {
            self.scan_slash()?;
        } else if self.scan_lt()? {
        } else {
            super::punct::scan_punct(&mut *self)?;
        }
        Ok(())
    }

    /// Push the trailing `Eof` token and hand over the token stream.
    fn finish(mut self) -> Vec<Token> {
        // The reference reads source as if a line terminator ended the last
        // line: end of input is always (last line + 1, column 1), even when
        // the file has no trailing newline.
        let (line, column) = if self.src.is_empty() || self.src.ends_with('\n') {
            (self.line, self.col)
        } else {
            (self.line + 1, 1)
        };
        self.out.push(Token {
            kind: TokenKind::Eof,
            span: Span {
                offset: self.src.len(),
                len: 0,
                line,
                column,
            },
            newline_before: self.newline_before,
        });
        self.out
    }

    /// Skips whitespace and comments; true when input was consumed.
    pub(crate) fn skip_trivia(&mut self) -> Result<bool, LexError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        // Byte-order mark: the reference strips a leading BOM before
        // scanning (a BOM-only file is an empty program).
        if self
            .src
            .get(self.i..)
            .is_some_and(|rest| rest.starts_with('\u{FEFF}'))
        {
            self.i += 3;
            self.col += 1;
            return Ok(true);
        }
        let c = self
            .src
            .get(self.i..)
            .and_then(|rest| rest.chars().next())
            .unwrap_or('\0');
        // Whitespace.
        if c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == '\u{0C}' {
            if c == '\n' {
                self.line += 1;
                self.col = 1;
                self.newline_before = true;
            } else if c == '\r' {
                // Treat CRLF as one terminator.
                if self.bytes.get(self.i + 1) == Some(&b'\n') {
                    self.i += 1;
                }
                self.line += 1;
                self.col = 1;
                self.newline_before = true;
            } else {
                self.col += 1;
            }
            self.i += 1;
            return Ok(true);
        }
        // Comments.
        if c == '/' && self.bytes.get(self.i + 1) == Some(&b'/') {
            self.i += 2;
            self.col += 2;
            while self.i < self.bytes.len() && self.bytes[self.i] != b'\n' {
                self.i += 1;
                self.col += 1;
            }
            return Ok(true);
        }
        if c == '/' && self.bytes.get(self.i + 1) == Some(&b'*') {
            self.i += 2;
            self.col += 2;
            let mut closed = false;
            while self.i < self.bytes.len() {
                if self.bytes[self.i] == b'*' && self.bytes.get(self.i + 1) == Some(&b'/') {
                    self.i += 2;
                    self.col += 2;
                    closed = true;
                    break;
                }
                if self.bytes[self.i] == b'\n' {
                    self.line += 1;
                    self.col = 1;
                    self.newline_before = true;
                } else {
                    self.col += 1;
                }
                self.i += 1;
            }
            if !closed {
                // Java `kError_BlockCommentNotTerminated` (at the comment
                // start); in recovery the rest of the file is comment.
                let error = lex_error(
                    start,
                    start_line,
                    start_col,
                    "/* found without matching */ .",
                );
                if !self.recover {
                    return Err(error);
                }
                self.deferred.push(error);
                self.i = self.bytes.len();
                return Ok(true);
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Scans an identifier or keyword.
    pub(crate) fn scan_ident(&mut self) {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        // Identifier / keyword, decoded by chars: the old byte-wise
        // `bytes[j] as char` test treated a non-ASCII lead byte as an
        // ident char and sliced mid-character (panic on `caf\u{e9}`).
        // Columns count chars, like the Java scanner.
        let mut j = self.i;
        let mut width = 0u32;
        while let Some(ch) = self.src.get(j..).and_then(|rest| rest.chars().next()) {
            if !is_ident_part(ch) {
                break;
            }
            j += ch.len_utf8();
            width += 1;
        }
        let text = self.src[start..j].to_string();
        self.col += width;
        self.i = j;
        let kind = keyword(&text).unwrap_or(TokenKind::Ident(text));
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
    }

    /// Decides division vs regex after `/`.
    pub(crate) fn scan_slash(&mut self) -> Result<(), LexError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        // `/`: comments were handled above; here decide division vs regex
        // literal via the previous-token lookback (mirrors `slash_state`).
        if self.prev == PrevClass::Div {
            let (kind, adv) = if self.bytes.get(self.i + 1) == Some(&b'=') {
                (TokenKind::SlashAssign, 2)
            } else {
                (TokenKind::Slash, 1)
            };
            self.col += sat_u32(adv);
            self.i += adv;
            self.prev = classify(&kind);
            self.out.push(push_token(
                kind,
                adv,
                start,
                start_line,
                start_col,
                self.newline_before,
            ));
            self.newline_before = false;
            return Ok(());
        }
        let (kind, len) = match scan_regex(self.src, start, start_line, start_col) {
            Ok(ok) => ok,
            Err(fail) => {
                if !self.recover {
                    return Err(fail.error);
                }
                self.deferred.push(fail.error);
                // Resume right after the offending char with no token
                // (mirrors `slashregexp_state`/`regexp_state` bailing to
                // `start_state`); the `/body/` attempt is discarded.
                let skipped = &self.src[start..fail.resume];
                if skipped.ends_with('\n') || skipped.ends_with('\r') {
                    self.line += 1;
                    self.col = 1;
                    self.newline_before = true;
                } else {
                    self.col += sat_u32(skipped.chars().count());
                }
                self.i = fail.resume;
                return Ok(());
            }
        };
        self.col += sat_u32(len);
        self.i += len;
        // A regex is a primary: a following `/` opens another regex,
        // mirroring `REGEXPLITERAL_TOKEN` not being in the div set.
        self.prev = PrevClass::Primary;
        self.out.push(push_token(
            kind,
            len,
            start,
            start_line,
            start_col,
            self.newline_before,
        ));
        self.newline_before = false;
        Ok(())
    }

    /// Probes `<` for an XML literal; true when consumed.
    pub(crate) fn scan_lt(&mut self) -> Result<bool, LexError> {
        let (start, start_line, start_col) = (self.i, self.line, self.col);
        let c = self.bytes[self.i] as char;
        // `<` in primary position opens an XML literal (mirrors the parser
        // dispatching `LESSTHAN_TOKEN` to `parseXMLLiteral`). It must lex
        // here — not in the parser — so `/` inside markup (e.g. `</a>`,
        // `<b/>`) never lexes as division/regex. After a complete primary
        // the `<` is relational instead. Two positions never open XML:
        // `.<` (an apply-type `Vector.<T>`, `DOTLESSTHAN_TOKEN` in Java)
        // and `new <` (a `LiteralVector`), checked via the previous token.
        // A failed scan falls back to plain `<` (covers `new <int>[…]` and
        // generics-ish shapes).
        if c == '<'
            && !matches!(self.prev, PrevClass::Div | PrevClass::Primary)
            && !matches!(
                self.out.last().map(|t: &Token| &t.kind),
                Some(TokenKind::Dot | TokenKind::KwNew)
            )
        {
            let mut recovery_end = None;
            match scan_xml_with_recovery(self.src, start, &mut recovery_end) {
                Ok(XmlProbe::Xml(segs, is_list, end)) => {
                    let len = end - start;
                    self.i = end;
                    self.prev = PrevClass::Primary;
                    let tok = push_token(
                        TokenKind::Xml { segs, is_list },
                        len,
                        start,
                        start_line,
                        start_col,
                        self.newline_before,
                    );
                    self.out.push(tok);
                    // Multiline XML literals: advance the line count so later
                    // tokens keep real positions (entity text is already decoded
                    // in `scan_xml`).
                    let slice = &self.src[start..end];
                    let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                    if let Some(nl) = slice.rfind('\n') {
                        self.line += newlines;
                        self.col = sat_u32(len - nl);
                    } else {
                        self.col += sat_u32(len);
                    }
                    self.newline_before = false;
                    return Ok(true);
                }
                Ok(XmlProbe::NotXml) => {
                    // Fall through to `<` as an operator.
                }
                Err(message) => {
                    if self.recover {
                        if let Some(end) = recovery_end {
                            self.deferred
                                .push(lex_error(start, start_line, start_col, &message));
                            let slice = &self.src[start..end];
                            let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                            self.line += newlines;
                            self.col = if let Some(nl) = slice.rfind('\n') {
                                sat_u32(slice.len() - nl)
                            } else {
                                self.col + sat_u32(slice.len())
                            };
                            self.i = end;
                            self.prev = PrevClass::Primary;
                            self.out.push(push_token(
                                TokenKind::Xml {
                                    segs: Vec::new(),
                                    is_list: false,
                                },
                                end - start,
                                start,
                                start_line,
                                start_col,
                                self.newline_before,
                            ));
                            self.newline_before = false;
                            return Ok(true);
                        }
                    }
                    // An unterminated `<!--` swallows to end of input (mirrors
                    // Java `skiperror(XML)` after the lexical error): later
                    // closes are reported missing instead of lexing comment
                    // text as code.
                    if message == "Syntax error." && self.src.get(start..start + 4) == Some("<!--")
                    {
                        let slice = &self.src[start..];
                        let newlines = sat_u32(slice.bytes().filter(|&b| b == b'\n').count());
                        self.line += newlines;
                        self.col = if let Some(nl) = slice.rfind('\n') {
                            sat_u32(slice.len() - nl)
                        } else {
                            self.col + sat_u32(slice.len())
                        };
                        self.i = self.src.len();
                    }
                    return Err(lex_error(start, start_line, start_col, &message));
                }
            }
        }
        Ok(false)
    }
}
