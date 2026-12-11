//! Statement-level recovery for `parse_all`: a failed item is recorded and
//! skipped to the next boundary, so one bad statement does not stop the parse.

use super::{PResult, Parser};
use crate::ast::{Expr, ExprKind, Stmt};
use crate::lexer::{Span, Token, TokenKind};

impl Parser {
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
        self.expect_terminator()?;
        Ok(Stmt::Expr(e))
    }
}
