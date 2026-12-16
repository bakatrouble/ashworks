//! Recursive-descent parser mirroring `Parser.parseProgram` /
//! `parseDirectives` over the ActionScript subset with E4X member forms.
//!
//! Grammar covered (see `docs/workflow/spike-asc.md` for the full table):
//! program, package, import/include, class/interface, function, var/const,
//! blocks, `if/while/do/for/switch/try/return/break/continue/throw/with`,
//! full expressions (assignment → postfix → primary, `new`/call/member,
//! array/object literals, `?:`, `as/is/instanceof/in`, `typeof`),
//! member forms (`.b`, `..b`, `.@b`, `.@ns::b`, `.(cond)`, `.<T>`,
//! `[e]`, `ns::b`, `(e)::b`, `@[e]`), `new Vector.<T>(…)` / `new <T>[…]`,
//! and E4X XML literals with entity decoding and tag matching.

use crate::ast::{Expr, ExprKind, FunctionSig, Program};
use crate::diag::AscCode;
use crate::lexer::{Span, Token, TokenKind};
use program::BlockKind;

// The Chumsky grammar is the production default. The handwritten
// recursive-descent parser is kept as an oracle/debug route (see
// `parse_handwritten` / `parse_all_handwritten` and the
// `ASC_PARSER=handwritten` runtime switch).
pub mod chumsky_spike;
pub mod decl;
pub mod define_parse;
pub mod depth;
pub mod e4x;
pub mod expr;
pub mod iface;
pub mod label;
pub mod member;
pub mod postfix;
pub mod primary;
pub mod program;
pub mod recover;
pub mod stmt;
pub mod ty;

pub use define_parse::{
    parse_all_with_defines, parse_script_body, parse_script_body_all, parse_with_defines,
};

/// Parse failure with a source position.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("{line}:{column}: {message}")]
pub struct ParseError {
    pub offset: usize,
    pub line: u32,
    pub column: u32,
    pub message: String,
    /// ASC code stamped at the failing production, so recovery decisions
    /// never have to parse `message`.
    pub code: AscCode,
}

pub(crate) type PResult<T> = Result<T, ParseError>;

/// `function` head: optional name and name span, signature, and
/// (getter, setter) flags.
pub(crate) type FunctionHead = (Option<String>, Option<Span>, FunctionSig, (bool, bool));

/// Parse a full compilation unit (mirrors `Parser.parseProgram`).
///
/// Uses the Chumsky grammar by default. Set `ASC_PARSER=handwritten` to
/// fall back to the handwritten parser (debug/oracle only), or call
/// [`parse_handwritten`] directly.
pub fn parse(src: &str) -> PResult<Program> {
    chumsky_spike::dispatch_parse(src).unwrap_or_else(|| parse_handwritten(src))
}

/// Parse with the handwritten parser, bypassing the Chumsky default.
/// Kept as a comparison oracle for tests and debugging.
#[doc(hidden)]
pub fn parse_handwritten(src: &str) -> PResult<Program> {
    define_parse::parse_handwritten_with_defines(src, &[])
}

/// Parse a full compilation unit collecting *every* syntax diagnostic
/// (mirrors the reference, which reports all errors instead of bailing
/// on the first). Statement-level recovery: a failed item is recorded
/// and skipped to the next boundary, so burst inputs yield one error
/// per broken statement. Returns `Ok` only when no error was recorded.
///
/// The compiler driver adopts this for every user-code stage
/// (`flex-compiler-core` ASC/MXML adapters and the generated-code
/// pass); `parse` remains the single-error form for internal
/// callers that probe already-validated text.
pub fn parse_all(src: &str) -> Result<Program, Vec<ParseError>> {
    chumsky_spike::dispatch_parse_all(src).unwrap_or_else(|| parse_all_handwritten(src))
}

/// Parse with handwritten recovery, bypassing the Chumsky default.
/// Kept as a comparison oracle for tests and debugging.
#[doc(hidden)]
pub fn parse_all_handwritten(src: &str) -> Result<Program, Vec<ParseError>> {
    define_parse::parse_all_handwritten_with_defines(src, &[])
}

pub(crate) struct Parser {
    pub(crate) toks: Vec<Token>,
    pub(crate) pos: usize,
    /// Injected tokens (splitting `>>`/`>>>`/`>=` into nested `>` closes,
    /// LIFO: `peek` reads the last element).
    pub(crate) pending: Vec<Token>,
    /// `false` while parsing a `for-in` binding target (`in` ends the
    /// target instead of forming a `BinOp::In`).
    allow_in: bool,
    /// When set, statement loops record errors and synchronize instead of
    /// bailing (`parse_all`); `parse` leaves this off.
    pub(crate) recover: bool,
    /// Diagnostics collected by recovery loops.
    pub(crate) errors: Vec<ParseError>,
    /// Token position where the last recovery started (progress guard).
    stall_at: Option<usize>,
    /// Enclosing-block kinds (`block_kind_stack`; empty at top level).
    pub(crate) block_kinds: Vec<BlockKind>,
    /// Live recursion depth for `enter_depth` guards (see `recover.rs`).
    depth: u32,
    /// `directiveString` from `Parser.parseAnnotatedDirectiveOrStatement`
    /// (`Parser.java:4293`): the token text right after a user-namespace
    /// attribute, captured before `parseAttributeList()` consumes it and
    /// used by `kError_Parser_ExpectingAnnotatableDirectiveAfterAttributes`
    /// (`:4370`). Set by the user-namespace path in `parse_qualifier_attrs`.
    pub(crate) user_ns_directive: Option<String>,
    /// `CONFIG::name` define values (`-define`), name → value text.
    /// `CONFIG::name { … }` blocks splice only when the value is truthy;
    /// undefined names are `Access of undefined property {name}.`
    pub(crate) defines: std::collections::HashMap<String, String>,
    /// Reference `positionOfMark` (`InputBuffer.java:459-470`) after an
    /// unterminated XML literal: `xmltext_state` never marks
    /// (`Scanner.java:1276-1312`), so the reference anchors its later
    /// diagnostics here instead of at Eof. Set by `finish_xml_literal`.
    pub(crate) sticky_mark: Option<Span>,
}

impl Parser {
    fn new(toks: Vec<Token>) -> Self {
        Self {
            toks,
            pos: 0,
            pending: Vec::new(),
            allow_in: true,
            recover: false,
            errors: Vec::new(),
            stall_at: None,
            block_kinds: Vec::new(),
            depth: 0,
            user_ns_directive: None,
            defines: std::collections::HashMap::new(),
            sticky_mark: None,
        }
    }

    pub(crate) fn peek(&self) -> &Token {
        if let Some(t) = self.pending.last() {
            return t;
        }
        &self.toks[self.pos.min(self.toks.len() - 1)]
    }

    pub(crate) fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    pub(crate) fn peek2_kind(&self) -> &TokenKind {
        if self.pending.len() >= 2 {
            return &self.pending[self.pending.len() - 2].kind;
        }
        if self.pending.len() == 1 {
            return self.toks.get(self.pos).map_or_else(
                || {
                    #[allow(
                        clippy::expect_used,
                        reason = "tokenize always terminates the stream with Eof"
                    )]
                    &self.toks.last().expect("token stream has Eof").kind
                },
                |t| &t.kind,
            );
        }
        self.toks.get(self.pos + 1).map_or_else(
            || {
                #[allow(
                    clippy::expect_used,
                    reason = "tokenize always terminates the stream with Eof"
                )]
                &self.toks.last().expect("token stream has Eof").kind
            },
            |t| &t.kind,
        )
    }

    pub(crate) fn span(&self) -> Span {
        self.peek().span
    }

    /// Span from `start` through the current peek position.
    pub(crate) fn span_thru(&self, start: Span) -> Span {
        let end = self.peek().span.offset;
        Span {
            offset: start.offset,
            len: end.saturating_sub(start.offset),
            line: start.line,
            column: start.column,
        }
    }

    /// Wrap an expression kind with the span from `start` to here.
    pub(crate) fn spanned(&self, start: Span, kind: ExprKind) -> Expr {
        Expr::new(kind, self.span_thru(start))
    }

    pub(crate) fn bump(&mut self) -> Token {
        if let Some(t) = self.pending.pop() {
            return t;
        }
        let t = self.toks[self.pos.min(self.toks.len() - 1)].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    /// Last token taken from the stream (used by XML snippet recovery to
    /// find where Java's `match(RIGHTBRACE)`/`skiperror` stopped).
    pub(crate) fn last_consumed(&self) -> Option<Token> {
        self.toks.get(self.pos.saturating_sub(1)).cloned()
    }

    /// Push a synthetic token to be peeked next (for `>`-close splitting).
    pub(crate) fn inject(&mut self, kind: TokenKind) {
        let s = self.peek().span;
        self.pending.push(Token {
            kind,
            span: Span {
                offset: s.offset,
                len: 0,
                line: s.line,
                column: s.column,
            },
            newline_before: false,
        });
    }

    pub(crate) fn err(&self, message: impl Into<String>) -> ParseError {
        self.err_coded(message, AscCode::Uncoded)
    }

    pub(crate) fn err_coded(&self, message: impl Into<String>, code: AscCode) -> ParseError {
        // After an unterminated XML literal the reference scanner stays in
        // `xmltext_state` (which never calls `mark()`), so every later error
        // anchored by `error(int)` uses the last `start_state` mark instead
        // of the current position. In this port the literal spans to Eof,
        // so a sticky mark reproduces those reference positions.
        let s = if matches!(self.peek_kind(), TokenKind::Eof) {
            self.sticky_mark.unwrap_or(self.peek().span)
        } else {
            self.peek().span
        };
        ParseError {
            offset: s.offset,
            line: s.line,
            column: s.column,
            message: message.into(),
            code,
        }
    }

    pub(crate) fn at(&self, kind: &TokenKind) -> bool {
        discriminant(self.peek_kind()) == discriminant(kind)
    }

    pub(crate) fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, kind: &TokenKind) -> PResult<Token> {
        if self.at(kind) {
            return Ok(self.bump());
        }
        // Java `match()`: `kError_Parser_ExpectedToken`, "expecting %s
        // before %s" with the expected class name and the found token
        // text-or-class.
        let error = self.err(format!(
            "Syntax error: expecting {} before {}.",
            kind.reference_name(),
            self.peek_kind().reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        // Recovery: record, then skip to the expected token like Java
        // `skiperror(expectedTokenClass)` (consuming it and whatever came
        // first), and continue as if it was found.
        self.errors.push(error);
        self.skip_to_match(kind);
        Ok(self.peek().clone())
    }

    /// Consume a statement terminator: `;`, or ASI (newline / `}` / EOF).
    /// Anything else abutting the statement is Java
    /// `kError_Parser_ExpectedSemicolon` ("expecting semicolon before %s").
    pub(crate) fn expect_terminator(&mut self) -> PResult<()> {
        self.expect_terminator_as("semicolon")
    }

    /// [`expect_terminator`](Parser::expect_terminator) with the expected
    /// token named in the diagnostic (Java `match()` ExpectedToken shape
    /// for stray closers after reference-like expression statements).
    pub(crate) fn expect_terminator_as(&mut self, expected: &str) -> PResult<()> {
        if self.eat(&TokenKind::Semi) {
            return Ok(());
        }
        // ASI: tolerate a missing `;` before `}`, at EOF, or after a newline.
        if matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof)
            || self.peek().newline_before
        {
            return Ok(());
        }
        let error = self.err(format!(
            "Syntax error: expecting {expected} before {}.",
            self.peek_kind().reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        // Recovery mirrors Java `matchSemicolon`: record, skip to `;`
        // (`{`/`}`/EOF stay for the caller), and continue. Java never shifts
        // after its `{`-retract, so the brace is scanned twice and opens two
        // nested blocks: re-inject it for the same brace accounting.
        self.errors.push(error);
        self.skip_to_match(&TokenKind::Semi);
        if matches!(self.peek_kind(), TokenKind::LBrace) {
            self.inject(TokenKind::LBrace);
        }
        Ok(())
    }

    /// Java `skiperror(int tokenId)`: skip forward to the expected token and
    /// consume it, so parsing continues after it. `{`/`}` are left for the
    /// caller (the Java `retract()` equivalent: the re-scan yields the same
    /// token), `;` is consumed except when matching `}`, and EOF stops the
    /// skip. Returns the consumed target token, if one was found.
    /// (`matches!` on the kind: `Ident` matches any identifier text, which
    /// is how a skipped-to name is adopted.)
    pub(crate) fn skip_to_match(&mut self, kind: &TokenKind) -> Option<Token> {
        loop {
            if self.at(kind) {
                return Some(self.bump());
            }
            match self.peek_kind() {
                TokenKind::Eof | TokenKind::RBrace => return None,
                TokenKind::Semi if !matches!(kind, TokenKind::RBrace) => {
                    self.bump();
                    return None;
                }
                TokenKind::LBrace if !matches!(kind, TokenKind::RBrace) => return None,
                _ => {
                    self.bump();
                }
            }
        }
    }
    /// Consume one `>` type-argument close, splitting multi-char tokens the
    /// way `parseTemplatizedTypeExpression` does with `changeLookahead`:
    /// `>>` → `>` + `>`, `>>>` → `>` + `>>`, `>=` → `>` + `=`,
    /// `>>=` → `>` + `>=`, `>>>=` → `>` + `>>=`.
    pub(crate) fn expect_gt_close(&mut self) -> PResult<()> {
        match self.peek_kind().clone() {
            TokenKind::Gt => {
                self.bump();
                Ok(())
            }
            TokenKind::Shr => {
                self.bump();
                self.inject(TokenKind::Gt);
                Ok(())
            }
            TokenKind::ShrU => {
                self.bump();
                self.inject(TokenKind::Gt);
                self.inject(TokenKind::Gt);
                Ok(())
            }
            TokenKind::GtEq => {
                self.bump();
                self.inject(TokenKind::Assign);
                Ok(())
            }
            TokenKind::ShrAssign => {
                self.bump();
                self.inject(TokenKind::GtEq);
                Ok(())
            }
            TokenKind::ShrUAssign => {
                self.bump();
                self.inject(TokenKind::ShrAssign);
                Ok(())
            }
            other => self.missing_gt_close(&other),
        }
    }
}

fn discriminant(k: &TokenKind) -> std::mem::Discriminant<TokenKind> {
    std::mem::discriminant(k)
}
