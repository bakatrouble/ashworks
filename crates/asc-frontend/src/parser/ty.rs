//! Parser: ty productions.

use super::{PResult, Parser};
use crate::ast::{Expr, TypeExpression};
use crate::lexer::{Span, Token, TokenKind};

impl Parser {
    pub(crate) fn parse_args(&mut self) -> PResult<Vec<Expr>> {
        let mut args = Vec::new();
        // Like Java `parseArguments`: only an empty `()` skips argument
        // parsing; at `}`/EOF the reference still reports the missing
        // expression (`expecting identifier ...`) before the `)` error.
        while !matches!(self.peek_kind(), TokenKind::RParen) {
            match self.parse_expr() {
                Ok(arg) => args.push(arg),
                // Recovery keeps the first error and lets the caller report
                // the missing `)` (mirrors the Java cascade); anything
                // already consumed stays consumed.
                Err(error) if self.recover => {
                    self.errors.push(error);
                    break;
                }
                Err(error) => return Err(error),
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(args)
    }

    // ---------- names / types ----------

    pub(crate) fn expect_ident(&mut self) -> PResult<String> {
        if matches!(self.peek_kind(), TokenKind::Ident(_)) {
            // `match` on the bumped token keeps the borrow checker happy.
            match self.bump().kind {
                TokenKind::Ident(s) => return Ok(s),
                _ => unreachable!(),
            }
        }
        // Java `parseIdentifierString`: anything else is
        // `kError_Parser_ExpectedToken` for the `identifier` class.
        let error = self.err(format!(
            "Syntax error: expecting identifier before {}.",
            self.peek_kind().reference_found()
        ));
        if !self.recover {
            return Err(error);
        }
        // Recovery mirrors Java `match(IDENTIFIER_TOKEN)`: record, skip to
        // an identifier (adopting its text), and continue.
        self.errors.push(error);
        match self.skip_to_match(&TokenKind::Ident(String::new())) {
            Some(Token {
                kind: TokenKind::Ident(s),
                ..
            }) => Ok(s),
            _ => Ok(String::new()),
        }
    }

    pub(crate) fn parse_dotted_name_allow_star(&mut self) -> PResult<(String, Option<Span>)> {
        let mut out = String::new();
        let mut last_dot = None;
        if self.eat(&TokenKind::Star) {
            return Ok(("*".to_string(), None));
        }
        out.push_str(&self.expect_ident()?);
        while self.at(&TokenKind::Dot) {
            last_dot = Some(self.span());
            self.bump();
            if self.eat(&TokenKind::Star) {
                out.push_str(".*");
                break;
            }
            out.push('.');
            out.push_str(&self.expect_ident()?);
        }
        Ok((out, last_dot))
    }

    /// A type in type position. Mirrors `TypeExpressionNode`:
    /// `SimpleTypeIdentifier ("." "<" TypeExpressionList ">")?` plus `*`
    /// and `void`, with an optional trailing `?` in annotation positions
    /// (`as`/`is`/`instanceof` pass `allow_nullable: false` so `?` still
    /// starts a ternary). `C.<T>` and dotted `a.b.<T>` apply forms share
    /// one path (Java's `DOTLESSTHAN_TOKEN`).
    pub(crate) fn parse_type_expression(
        &mut self,
        allow_nullable: bool,
    ) -> PResult<TypeExpression> {
        self.enter_depth()?;
        let result = self.parse_type_expression_inner(allow_nullable);
        self.leave_depth();
        result
    }

    fn parse_type_expression_inner(&mut self, allow_nullable: bool) -> PResult<TypeExpression> {
        let start = self.span();
        if self.eat(&TokenKind::Star) {
            return Ok(TypeExpression {
                base: "*".to_string(),
                args: Vec::new(),
                nullable: false,
                span: self.span_thru(start),
            });
        }
        // `void` is a valid return type.
        if matches!(self.peek_kind(), TokenKind::KwVoid) {
            self.bump();
            return Ok(TypeExpression {
                base: "void".to_string(),
                args: Vec::new(),
                nullable: false,
                span: self.span_thru(start),
            });
        }
        let mut base = self.expect_ident()?;
        let mut args = Vec::new();
        loop {
            // `.<T, …>` apply-type: `.` directly followed by `<`.
            if matches!(self.peek_kind(), TokenKind::Dot)
                && matches!(self.peek2_kind(), TokenKind::Lt)
            {
                self.bump();
                self.bump();
                args = self.parse_type_args()?;
                break;
            }
            if matches!(self.peek_kind(), TokenKind::Dot) {
                self.bump();
                base.push('.');
                base.push_str(&self.expect_ident()?);
                continue;
            }
            break;
        }
        let nullable = allow_nullable && self.eat(&TokenKind::Question);
        Ok(TypeExpression {
            base,
            args,
            nullable,
            span: self.span_thru(start),
        })
    }

    /// `T, … >` after `.<` was consumed.
    pub(crate) fn parse_type_args(&mut self) -> PResult<Vec<TypeExpression>> {
        let mut args = Vec::new();
        loop {
            args.push(self.parse_type_expression(true)?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_gt_close()?;
        Ok(args)
    }
}
