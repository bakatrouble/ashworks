//! Single-pass scanner state (mirrors `Scanner` instance fields).

use super::gaps::{Gap, Mark, build_gaps};
use super::logos_token::RawToken;
use super::regex::{PrevClass, classify, scan_regex};
use super::token::{
    LexError, LitSpan, Span, Token, TokenKind, is_ident_start, is_identifier_part_char, keyword,
    lex_error, push_token, sat_u32, unexpected_char_error,
};
use logos::Logos;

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
    /// Opt-in trivia recording (`tokenize_with_trivia`): when set,
    /// skipped comment/Other spans land in `trivia_spans` for the
    /// gap builder. Off on the compiler path (one bool check per
    /// comment, no allocation).
    pub(crate) record_trivia: bool,
    pub(crate) trivia_spans: Vec<(usize, usize, Mark)>,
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
            record_trivia: false,
            trivia_spans: Vec::new(),
        }
    }

    /// Run the scan loop to the end of input plus the trailing `Eof` token.
    pub(crate) fn run(mut self) -> Result<Vec<Token>, LexError> {
        while self.i < self.bytes.len() {
            self.step()?;
        }
        Ok(self.finish())
    }

    /// Like [`Self::run`] with trivia recording: also returns one
    /// [`Gap`] per token (including the trailing `Eof` gap).
    pub(crate) fn run_with_trivia(mut self) -> Result<(Vec<Token>, Vec<Gap>), LexError> {
        self.record_trivia = true;
        while self.i < self.bytes.len() {
            self.step()?;
        }
        Ok(self.finish_trivia())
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

    /// Recovery scan with trivia recording (see
    /// [`Self::run_with_trivia`]).
    pub(crate) fn run_all_with_trivia(mut self) -> (Vec<Token>, Vec<Gap>, Vec<LexError>) {
        self.recover = true;
        self.record_trivia = true;
        while self.i < self.bytes.len() {
            if let Err(error) = self.step() {
                self.deferred.push(error);
                self.skip_one();
            }
        }
        let errors = std::mem::take(&mut self.deferred);
        let (toks, gaps) = self.finish_trivia();
        (toks, gaps, errors)
    }

    /// Note one skipped trivia span (no-op unless recording).
    fn record(&mut self, start: usize, stop: usize, mark: Mark) {
        if self.record_trivia {
            self.trivia_spans.push((start, stop, mark));
        }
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

    /// Bare `Syntax error.` at `at` carrying the offending character.
    fn unexpected_char(&self, at: usize) -> LexError {
        unexpected_char_error(at, self.line, self.col, self.src[at..].chars().next())
    }

    /// One scan-loop iteration (trivia plus one token).
    fn step(&mut self) -> Result<(), LexError> {
        if self.skip_trivia()? {
            return Ok(());
        }
        let start = self.i;
        let mut lexer = RawToken::lexer(&self.src[start..]);
        let raw = match lexer.next() {
            Some(Ok(token)) => token,
            Some(Err(())) if self.src[start..].chars().next().is_some_and(is_ident_start) => {
                RawToken::Identifier
            }
            _ => return Err(self.unexpected_char(start)),
        };
        // Logos and Rust may use different Unicode table versions. Preserve
        // the scanner's identifier definition when those tables differ.
        let len = if raw == RawToken::Identifier {
            let rest = &self.src[start..];
            if !rest.chars().next().is_some_and(is_ident_start) {
                return Err(self.unexpected_char(start));
            }
            rest.char_indices()
                .find(|&(_, ch)| !is_identifier_part_char(ch))
                .map_or(rest.len(), |(offset, _)| offset)
        } else {
            lexer.span().end
        };
        match raw {
            RawToken::Quote => self.scan_string()?,
            RawToken::Slash | RawToken::SlashAssign => self.scan_slash()?,
            RawToken::InvalidHex => return Err(self.unexpected_char(start)),
            RawToken::Lt | RawToken::LtEq | RawToken::Shl | RawToken::ShlAssign
                if self.scan_lt()? => {}
            other => {
                let text = &self.src[start..start + len];
                let kind = match other {
                    RawToken::Identifier => keyword(text)
                        .unwrap_or_else(|| TokenKind::Ident(ash_ids::Symbol::intern(text))),
                    // Span-carried: the payload range is
                    // the token's own range in the source.
                    RawToken::Number => TokenKind::Number(LitSpan { offset: start, len }),
                    punct => punct
                        .punctuation()
                        .ok_or_else(|| self.unexpected_char(start))?,
                };
                self.i += len;
                self.col += sat_u32(text.chars().count());
                self.prev = classify(&kind);
                self.out.push(push_token(
                    kind,
                    len,
                    start,
                    self.line,
                    self.col - sat_u32(text.chars().count()),
                    self.newline_before,
                ));
                self.newline_before = false;
            }
        }
        Ok(())
    }

    /// Push the trailing `Eof` token and hand over the token stream.
    fn finish(mut self) -> Vec<Token> {
        self.push_eof();
        self.out
    }

    /// [`Self::finish`] plus the recorded trivia gaps.
    fn finish_trivia(mut self) -> (Vec<Token>, Vec<Gap>) {
        self.push_eof();
        let gaps = build_gaps(self.src, &self.out, &self.trivia_spans);
        (self.out, gaps)
    }

    fn push_eof(&mut self) {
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
            self.record(start, self.i, Mark::Other);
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
        // Java's ASC scanner silently skips C0 controls other than the
        // whitespace controls above: they never produce a lexical
        // diagnostic. Discard them as trivia with only a column bump.
        if c.is_ascii_control() && c != '\0' {
            self.col += 1;
            self.i += 1;
            self.record(start, self.i, Mark::Other);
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
            self.record(start, self.i, Mark::Line);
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
                self.record(start, self.i, Mark::Block);
                return Ok(true);
            }
            self.record(start, self.i, Mark::Block);
            return Ok(true);
        }
        Ok(false)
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
}
