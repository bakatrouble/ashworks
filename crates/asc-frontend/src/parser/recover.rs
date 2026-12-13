//! Statement-level recovery for `parse_all`: a failed item is recorded and
//! skipped to the next boundary, so one bad statement does not stop the parse.

use super::{PResult, Parser};
use crate::ast::{Expr, ExprKind, Stmt};
use crate::lexer::{Span, Token, TokenKind};

/// Maximum live parser recursion (`parse_expr` nesting, blocks, prefix
/// unary chains, type nesting). Debug-build probes overflow an 8 MiB
/// main stack at ~150 nested parens / ~300 blocks, and a 2 MiB test
/// thread well before 64 guarded levels; 32 keeps a wide margin on both
/// while leaving ordinary generated code (≤ ~20) untouched.
pub(crate) const MAX_PARSE_DEPTH: u32 = 32;
/// Maximum steps in one iterative chain (postfix `.a.b…`, binary
/// `a+b+…`): bounds left-deep AST spines so dropping or walking the tree
/// cannot overflow either.
pub(crate) const MAX_CHAIN_STEPS: u32 = 256;
/// Maximum total AST depth accepted after a successful parse (iterative
/// check in [`check_ast_depth`]); protects recursive semantic/emitter
/// walkers and derived `Drop`/`Clone` on the tree.
pub(crate) const MAX_AST_DEPTH: u32 = 512;

impl Parser {
    /// Enter one guarded recursion level; error once `MAX_PARSE_DEPTH` is
    /// exceeded (clean `ParseError`, not a stack overflow).
    pub(crate) fn enter_depth(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            self.depth -= 1;
            return Err(self.err("Syntax error: input nested too deeply."));
        }
        Ok(())
    }

    pub(crate) fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Count one iterative chain step (postfix/binary spine); error past
    /// `MAX_CHAIN_STEPS` so left-deep trees stay drop/walk-safe.
    pub(crate) fn chain_step(&self, steps: &mut u32) -> PResult<()> {
        *steps += 1;
        if *steps > MAX_CHAIN_STEPS {
            return Err(self.err("Syntax error: input nested too deeply."));
        }
        Ok(())
    }
    /// Run one statement-loop iteration under recovery: a failure with
    /// recovery armed is recorded, skipped past, and the loop continues
    /// (`Ok(None)`); otherwise the item (or the error) propagates.
    pub(crate) fn recover<T>(&mut self, result: PResult<T>) -> PResult<Option<T>> {
        match result {
            Ok(item) => Ok(Some(item)),
            Err(error) if self.recover => {
                // A second failure at the same token must consume something,
                // or the enclosing loop would retry it forever.
                let stalled = self.stall_at == Some(self.pos);
                self.stall_at = Some(self.pos);
                self.errors.push(error);
                if stalled && !matches!(self.peek_kind(), TokenKind::Eof) {
                    self.bump();
                }
                self.synchronize();
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Skip to a likely statement boundary after a recovered error: `;`
    /// (consumed), `}` / EOF (left for the enclosing loop), or a
    /// statement/declaration starter (re-parsed from there). Always
    /// terminates: every arm returns or consumes a token.
    ///
    /// Groups opened by the skipped text are skipped whole: a closer that
    /// matches one of them is part of the skipped text, so `finally {}` in
    /// a body does not end the body, and the `var` inside
    /// `for eachx (var i ...)` is not a statement start. The token at the
    /// error position does not open a group (`function( add(...` leaves
    /// that first `(` unmatched).
    pub(crate) fn synchronize(&mut self) {
        let mut depth: usize = 0;
        let mut steps: usize = 0;
        loop {
            steps += 1;
            match self.peek_kind() {
                TokenKind::LBrace | TokenKind::LParen | TokenKind::LBracket => {
                    if steps > 1 {
                        depth += 1;
                    }
                    self.bump();
                }
                TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket if depth > 0 => {
                    depth -= 1;
                    self.bump();
                }
                TokenKind::Eof => return,
                _ if depth > 0 => {
                    self.bump();
                }
                TokenKind::RBrace
                | TokenKind::KwVar
                | TokenKind::KwConst
                | TokenKind::KwFunction
                | TokenKind::KwClass
                | TokenKind::KwInterface
                | TokenKind::KwImport
                | TokenKind::KwReturn
                | TokenKind::KwIf
                | TokenKind::KwWhile
                | TokenKind::KwFor
                | TokenKind::KwSwitch
                | TokenKind::KwTry
                | TokenKind::KwThrow
                | TokenKind::KwBreak
                | TokenKind::KwContinue
                | TokenKind::KwWith
                | TokenKind::KwUse
                | TokenKind::KwPackage
                | TokenKind::KwNamespace => return,
                TokenKind::Semi => {
                    self.bump();
                    return;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }
}

impl Parser {
    /// Missing operand in primary position (Java `parsePrimaryExpression`
    /// falling through to `parseTypename`): `kError_Parser_ExpectedToken`
    /// for the `identifier` class, with recovery skipping to the adopted
    /// name.
    pub(crate) fn missing_primary_operand(
        &mut self,
        start: Span,
        other: &TokenKind,
    ) -> PResult<Expr> {
        let error = self.err(format!(
            "Syntax error: expecting identifier before {}.",
            other.reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        self.errors.push(error);
        let name = match self.skip_to_match(&TokenKind::Ident(String::new())) {
            Some(Token {
                kind: TokenKind::Ident(s),
                ..
            }) => s,
            _ => String::new(),
        };
        Ok(self.spanned(start, ExprKind::Ident(name)))
    }
}

impl Parser {
    /// Finish an expression statement after `parse_expr`: the plain
    /// terminator check, or — once an error was recorded and the lookahead
    /// is not semicolon-like — Java `parseAnnotatedDirectiveOrStatement`'s
    /// gated path. Attribute-like temps continue silently; anything else
    /// ends the directive with `null`, breaking the block loop at
    /// `match(RBRACE)` (emulated by reporting the missing `}` here and
    /// skipping to it, re-injecting the close at end of input so the block
    /// end consumes it without a second diagnostic).
    pub(crate) fn finish_expr_stmt(&mut self, e: Expr) -> PResult<Stmt> {
        // Java `parseAnnotatedDirectiveOrStatement`: a bare reference-like
        // expression at statement position is an attribute temp; when `{`
        // follows it opens the block without a terminator diagnostic and
        // without re-injecting the brace. Reference probes: `foo {`,
        // `foo.bar {`, `foo\n{` are silent, while `foo() {`, `foo = 1 {`
        // and `1 {` all report `expecting semicolon before leftbrace`.
        // The old path reported the semicolon error and re-injected the
        // brace, so a closed block left a phantom unmatched `{` whose EOF
        // cascade was an extra `expecting rightbrace before end of program`
        // (the UTF-16 BOM case).
        if matches!(
            e.kind,
            ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. }
        ) && matches!(self.peek_kind(), TokenKind::LBrace)
        {
            return Ok(Stmt::Expr(e));
        }
        if !self.errors.is_empty()
            && !matches!(
                self.peek_kind(),
                TokenKind::Semi | TokenKind::RBrace | TokenKind::Eof
            )
            && !self.peek().newline_before
        {
            let attr_like = matches!(
                e.kind,
                ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. }
            );
            if attr_like {
                return Ok(Stmt::Expr(e));
            }
            let error = self.err(format!(
                "Syntax error: expecting rightbrace before {}.",
                self.peek_kind().reference_found()
            ));
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
            self.skip_to_match(&TokenKind::RBrace);
            if matches!(self.peek_kind(), TokenKind::Eof) {
                self.inject(TokenKind::RBrace);
            }
            return Ok(Stmt::Expr(e));
        }
        // Stray closer after a reference-like statement expression: the
        // reference leaves the directive best-guess-style, so the next
        // statement parse meets `)`/`]` expecting an identifier (probed:
        // `co)unt;`, `a.b)unt;`, `ns::co)unt;`, `arr[0])unt;`, `[1,2])unt;`
        // vs `foo())unt;`, `1)unt;`, `x = co)unt;` — the last two contexts
        // keep the semicolon wording). `mu-as-inject-rparen` shape.
        if reference_like(&e)
            && matches!(self.peek_kind(), TokenKind::RParen | TokenKind::RBracket)
            && !self.peek().newline_before
        {
            self.expect_terminator_as("identifier")?;
        } else {
            self.expect_terminator()?;
        }
        Ok(Stmt::Expr(e))
    }

    /// `try` without catch/finally recovery (`as3-z-trynaked-00`):
    /// record the catch/finally error, parse the following statement
    /// as try-block content, and let a terminating `;` raise the
    /// rightbrace error the reference cascades. Non-recovery parses
    /// keep the single fatal error.
    pub(crate) fn recover_try_cascade(
        &mut self,
        first: super::ParseError,
        body: Box<Stmt>,
    ) -> PResult<Stmt> {
        if !self.recover {
            return Err(first);
        }
        self.errors.push(first);
        match self.peek_kind().clone() {
            TokenKind::RBrace | TokenKind::Eof => {}
            TokenKind::Semi => {
                self.errors
                    .push(self.err("Syntax error: expecting rightbrace before semicolon."));
                self.bump();
            }
            _ => match self.parse_expr() {
                Ok(_) => {
                    if matches!(self.peek_kind(), TokenKind::Semi) {
                        self.errors
                            .push(self.err("Syntax error: expecting rightbrace before semicolon."));
                        self.bump();
                    }
                }
                Err(e) => self.errors.push(e),
            },
        }
        Ok(Stmt::Try {
            body,
            catches: Vec::new(),
            finally: None,
        })
    }
}

/// Reference-like statement expressions (Java `isAttribute()` temps plus
/// array literals and parenthesized references): a stray `)`/`]` after
/// one reports `expecting identifier before …`, anything else reports
/// the semicolon wording. Probed against the reference compiler.
fn reference_like(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(_)
        | ExprKind::Qualified(_)
        | ExprKind::Member { .. }
        | ExprKind::Array(_) => true,
        ExprKind::Paren(items) if items.len() == 1 => reference_like(&items[0]),
        _ => false,
    }
}
