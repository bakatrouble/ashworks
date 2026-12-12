//! Parser: primary productions.

use super::{PResult, ParseError, Parser};
use crate::ast::{Expr, ExprKind, FunctionDef, Qualified, TypeExpression, XmlPart};
use crate::lexer::tokenize;
use crate::lexer::{Span, TokenKind, XmlSeg};

impl Parser {
    /// An `@…` qualified name: `@name`, `@*`, `@[e]`, or `@ns::tail`.
    /// Mirrors `parseSimpleQualifiedIdentifier` with `is_attr`.
    pub(crate) fn parse_at_qualified(&mut self) -> PResult<Qualified> {
        if self.is_name_start() && matches!(self.peek2_kind(), TokenKind::ColonColon) {
            let start = self.span();
            let qname = self.parse_member_name()?;
            let qs = self.span_thru(start);
            self.expect(&TokenKind::ColonColon)?;
            let qe = Expr::new(ExprKind::Ident(qname), qs);
            self.parse_qualified_tail(Some(qe), true)
        } else {
            self.parse_qualified_tail(None, true)
        }
    }

    /// The tail of a qualified name after `::` (or after `@`): `name`, `*`,
    /// or `[expr]`. Mirrors `parseSimpleQualifiedIdentifier`'s tail.
    pub(crate) fn parse_qualified_tail(
        &mut self,
        qualifier: Option<Expr>,
        is_attr: bool,
    ) -> PResult<Qualified> {
        if self.eat(&TokenKind::LBracket) {
            let idx = self.parse_expr()?;
            self.expect(&TokenKind::RBracket)?;
            return Ok(Qualified {
                qualifier: qualifier.map(Box::new),
                name: None,
                computed: Some(Box::new(idx)),
                is_attr,
            });
        }
        let name = self.parse_member_name()?;
        Ok(Qualified {
            qualifier: qualifier.map(Box::new),
            name: Some(name),
            computed: None,
            is_attr,
        })
    }

    pub(crate) fn parse_new_or_primary(&mut self) -> PResult<Expr> {
        if matches!(self.peek_kind(), TokenKind::KwNew) {
            let start = self.span();
            self.bump();
            // `new <T>[…]` vector literal (mirrors `parseVectorLiteral`
            // via `parseShortNewExpression`).
            if matches!(self.peek_kind(), TokenKind::Lt) {
                let e = self.parse_new_vector_literal(start)?;
                return self.finish_postfix(e);
            }
            // `new` operand (possibly chained: `new new C()`).
            let operand = if matches!(self.peek_kind(), TokenKind::KwNew) {
                self.parse_new_or_primary()?
            } else {
                self.parse_primary()?
            };
            let operand = self.finish_new_prime(operand)?;
            // `new C(args)` binds the arguments to `new` (mirrors
            // `parseShortNewSubexpression`).
            let mut e = if matches!(self.peek_kind(), TokenKind::LParen) {
                self.bump();
                let args = self.parse_args()?;
                self.expect(&TokenKind::RParen)?;
                self.spanned(
                    start,
                    ExprKind::New {
                        callee: Box::new(operand),
                        args,
                    },
                )
            } else {
                self.spanned(
                    start,
                    ExprKind::New {
                        callee: Box::new(operand),
                        args: Vec::new(),
                    },
                )
            };
            // Trailing chains (`new C().x`, `new C()()`).
            e = self.finish_postfix(e)?;
            return Ok(e);
        }
        self.parse_primary()
    }

    /// `new <T, …>[items]` after `new <` was consumed (mirrors
    /// `parseVectorLiteral`: `'<' TypeExpressionList '>' '[' ElementList ']'`).
    pub(crate) fn parse_new_vector_literal(&mut self, start: Span) -> PResult<Expr> {
        self.expect(&TokenKind::Lt)?;
        let mut tys = vec![self.parse_type_expression(true)?];
        while self.eat(&TokenKind::Comma) {
            tys.push(self.parse_type_expression(true)?);
        }
        self.expect_gt_close()?;
        self.expect(&TokenKind::LBracket)?;
        let mut items = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBracket | TokenKind::Eof) {
            // Elisions `[, ,]` tolerated as `null` (mirrors `parseElementList`
            // with `allow_empty`).
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.bump();
                let ns = self.span();
                items.push(self.spanned(ns, ExprKind::Null));
                continue;
            }
            items.push(self.parse_expr()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBracket)?;
        let ty = if tys.len() == 1 {
            #[allow(clippy::expect_used, reason = "tys.len() == 1 checked just above")]
            tys.pop().expect("one type arg")
        } else {
            // Multi-type lists have no structural shape; keep the printed
            // form (only reachable via `new <A, B>[…]`).
            let joined = tys
                .iter()
                .map(crate::ast::TypeExpression::qualified)
                .collect::<Vec<_>>()
                .join(", ");
            let tspan = self.span_thru(start);
            TypeExpression {
                base: joined,
                args: Vec::new(),
                nullable: false,
                span: tspan,
            }
        };
        Ok(self.spanned(start, ExprKind::Vector { ty, items }))
    }

    pub(crate) fn parse_primary(&mut self) -> PResult<Expr> {
        let start = self.span();
        match self.peek_kind().clone() {
            TokenKind::KwNull => {
                self.bump();
                Ok(self.spanned(start, ExprKind::Null))
            }
            TokenKind::KwTrue => {
                self.bump();
                Ok(self.spanned(start, ExprKind::Bool(true)))
            }
            TokenKind::KwFalse => {
                self.bump();
                Ok(self.spanned(start, ExprKind::Bool(false)))
            }
            TokenKind::KwThis => {
                self.bump();
                Ok(self.spanned(start, ExprKind::This))
            }
            TokenKind::KwSuper => {
                self.bump();
                Ok(self.spanned(start, ExprKind::Super))
            }
            TokenKind::Number(_) => {
                let t = self.bump();
                match t.kind {
                    TokenKind::Number(s) => Ok(self.spanned(start, ExprKind::Number(s))),
                    _ => unreachable!(),
                }
            }
            TokenKind::Str(_) => {
                let t = self.bump();
                match t.kind {
                    TokenKind::Str(s) => Ok(self.spanned(start, ExprKind::Str(s))),
                    _ => unreachable!(),
                }
            }
            TokenKind::Regex { .. } => {
                let t = self.bump();
                match t.kind {
                    TokenKind::Regex { pattern, flags } => {
                        Ok(self.spanned(start, ExprKind::Regex { pattern, flags }))
                    }
                    _ => unreachable!(),
                }
            }
            // `<` only reaches primary position when the lexer's XML scan
            // declined it (e.g. `new <int>[…]` is handled before here);
            // relational `<` never reaches here. Like any unexpected token
            // in primary position, the reference reports
            // `kError_Parser_ExpectedPrimaryExprBefore` ("%s is unexpected").
            TokenKind::Lt => Err(self.err(format!(
                "Syntax error: {} is unexpected.",
                self.peek_kind().reference_found()
            ))),
            // E4X literal, scanned by the lexer (mirrors
            // `parsePrimaryExpression` dispatching `LESSTHAN_TOKEN` to
            // `parseXMLLiteral`).
            TokenKind::Xml { .. } => {
                let t = self.bump();
                match t.kind {
                    TokenKind::Xml { segs, is_list } => {
                        let ts = t.span;
                        self.finish_xml_literal(ts, segs, is_list)
                    }
                    _ => unreachable!(),
                }
            }
            TokenKind::LParen => self.parse_paren(start),
            TokenKind::LBracket => self.parse_array(start),
            TokenKind::LBrace => self.parse_object_literal(),
            TokenKind::KwFunction => self.parse_function_expr(start),
            // `@…` attribute reference (mirrors `parseAttributeExpression`):
            // `@name`, `@ns::name`, `@[expr]`.
            TokenKind::At => {
                self.bump();
                let q = self.parse_at_qualified()?;
                Ok(self.spanned(start, ExprKind::Qualified(q)))
            }
            TokenKind::Ident(_)
            | TokenKind::KwPublic
            | TokenKind::KwPrivate
            | TokenKind::KwProtected => {
                // Java `parsePrimaryExpression` turns these into identifiers.
                let name = match self.bump().kind {
                    TokenKind::Ident(s) => s,
                    other => other.keyword_text().unwrap_or("?").to_string(),
                };
                Ok(self.spanned(start, ExprKind::Ident(name)))
            }
            // Type-ish keywords usable as identifiers (`void`, `as`, …).
            // Anything else in primary position is Java
            // `parsePrimaryExpression` falling through to `parseTypename`.
            // `catch`/`finally`/`else` keep the `ExpectedPrimaryExprBefore`
            // shape ("%s is unexpected"); `<` keeps ours (the lexer only
            // reaches here for non-XML `<`).
            TokenKind::KwCatch | TokenKind::KwFinally | TokenKind::KwElse => {
                Err(self.err(format!(
                    "Syntax error: {} is unexpected.",
                    self.peek_kind().reference_found()
                )))
            }
            other => self.missing_primary_operand(start, &other),
        }
    }

    // ---------- E4X (XML literals) ----------

    /// Convert a lexed `Xml` token into `ExprKind::Xml`, parsing each `{…}`
    /// source with a fresh sub-parser (snippet-relative positions are a
    /// documented spike limitation). The later pass wraps embedded
    /// expressions in `[[ToXMLString]]`/`[[ToXMLAttrString]]` invokes.
    pub(crate) fn finish_xml_literal(
        &mut self,
        ts: Span,
        segs: Vec<XmlSeg>,
        is_list: bool,
    ) -> PResult<Expr> {
        let mut parts = Vec::with_capacity(segs.len());
        for seg in segs {
            match seg {
                // `Raw` (comments/CDATA/PIs) is kept verbatim: entities in
                // CDATA must not decode.
                XmlSeg::Text(t) | XmlSeg::Raw(t) => parts.push(XmlPart::Text(t)),
                XmlSeg::Code(code) => {
                    let mut e = Self::parse_snippet_expr(&code)?;
                    e.span = ts;
                    parts.push(XmlPart::Expr(Box::new(e)));
                }
            }
        }
        Ok(self.spanned(ts, ExprKind::Xml { parts, is_list }))
    }

    /// Parse one expression from a snippet (used for `{…}` embeddings).
    pub(crate) fn parse_snippet_expr(code: &str) -> PResult<Expr> {
        let toks = tokenize(code).map_err(|e| ParseError {
            offset: e.offset,
            line: e.line,
            column: e.column,
            message: e.message,
        })?;
        let mut sub = Parser::new(toks);
        let e = sub.parse_expr()?;
        if !matches!(sub.peek_kind(), TokenKind::Eof) {
            return Err(sub.err(format!(
                "expected end of embedded expression, found {}",
                sub.peek_kind()
            )));
        }
        Ok(e)
    }

    /// `(…)` / `(a, b)` groups (mirrors `ParenExpressionNode` /
    /// `ParenListExpressionNode`).
    fn parse_paren(&mut self, start: Span) -> PResult<Expr> {
        self.bump();
        if matches!(self.peek_kind(), TokenKind::RParen) {
            self.bump();
            return Ok(self.spanned(start, ExprKind::Paren(vec![])));
        }
        let first = self.parse_expr()?;
        if self.eat(&TokenKind::Comma) {
            let mut items = vec![first];
            while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
                items.push(self.parse_expr()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen)?;
            Ok(self.spanned(start, ExprKind::Paren(items)))
        } else {
            self.expect(&TokenKind::RParen)?;
            Ok(self.spanned(start, ExprKind::Paren(vec![first])))
        }
    }

    /// `[…]` array literals (mirrors `parseElementList`).
    pub(crate) fn parse_array(&mut self, start: Span) -> PResult<Expr> {
        self.bump();
        let mut items = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBracket | TokenKind::Eof) {
            // Elisions `[, ,]` tolerated as `null`.
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.bump();
                let ns = self.span();
                items.push(self.spanned(ns, ExprKind::Null));
                continue;
            }
            items.push(self.parse_expr()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
            if matches!(self.peek_kind(), TokenKind::RBracket) {
                break;
            }
        }
        self.expect(&TokenKind::RBracket)?;
        Ok(self.spanned(start, ExprKind::Array(items)))
    }

    /// `function [name](params): ret { body }` in expression position.
    fn parse_function_expr(&mut self, start: Span) -> PResult<Expr> {
        self.bump();
        let (name, name_span, sig, accessor) = self.parse_function_head()?;
        self.push_block(super::program::BlockKind::Function);
        let parsed = self.parse_block_closed();
        self.pop_block();
        let (body, close_span) = match parsed {
            Ok((stmts, close)) => (Some(stmts), Some(close)),
            Err(error) if self.recover => {
                self.errors.push(error);
                self.synchronize();
                (None, None)
            }
            Err(error) => return Err(error),
        };
        Ok(self.spanned(
            start,
            ExprKind::Function(Box::new(FunctionDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
                name,
                name_span,
                sig,
                body,
                close_span,
                is_getter: accessor.0,
                is_setter: accessor.1,
                span: start,
            })),
        ))
    }

    pub(crate) fn parse_object_literal(&mut self) -> PResult<Expr> {
        let start = self.span();
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            let key = match self.bump().kind {
                TokenKind::Ident(s) | TokenKind::Str(s) | TokenKind::Number(s) => s,
                other => {
                    return Err(self.err(format!("expected object key, found {other}")));
                }
            };
            self.expect(&TokenKind::Colon)?;
            let value = self.parse_expr()?;
            fields.push((key, value));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(self.spanned(start, ExprKind::Object(fields)))
    }
}
