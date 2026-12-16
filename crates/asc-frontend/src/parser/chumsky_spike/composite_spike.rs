//! Composite primary expressions: object literals and function literals.

use super::decl::function_head;
use super::error::SpikeError;
use super::stmt::block_body;
use super::tokens::{BP, Ctx, Tok, choice_bp, expect_insert, kind_is, peek_kind};
use crate::ast::{Expr, ExprKind, FunctionDef, ObjectKey};
use crate::lexer::TokenKind;
use chumsky::prelude::*;

pub(crate) fn object_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    let key = super::tokens::any_tok().try_map(|tok, span| match &tok.kind {
        TokenKind::Ident(s) => Ok(ObjectKey::Ident(s.clone())),
        TokenKind::Str(s) => Ok(ObjectKey::Str(s.clone())),
        TokenKind::Number(s) => Ok(ObjectKey::Num(s.clone())),
        other => Err(SpikeError::at(
            SimpleSpan::from(span.end..span.end),
            format!("expected object key, found {other}"),
        )),
    });
    let field = key.then(expect_insert(ctx, TokenKind::Colon).ignore_then(self_expr.clone()));
    // Commit after `{`: a bad first key must fail the object
    // alternative with the key diagnostic (furthest-start merge
    // then prefers it over the leaf dispatch at `{`), not degrade
    // to an empty object with an insert-recovered `}` error.
    let fields = choice_bp![
        peek_kind(&TokenKind::RBrace)
            .ignore_then(empty::<_, super::tokens::SpikeExtra>().to(Vec::new()))
            .boxed(),
        super::tokens::separated1(field.clone().boxed(), field.boxed()),
    ];
    let trailing_comma = kind_is(&TokenKind::Comma)
        .then_ignore(peek_kind(&TokenKind::RBrace))
        .or_not()
        .ignored();
    let object = kind_is(&TokenKind::LBrace)
        .then(fields)
        .then_ignore(trailing_comma)
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map_with(|(tok, fields): (Tok<'_>, Vec<(ObjectKey, Expr)>), extra| {
            Expr::new(
                ExprKind::Object(fields),
                super::tokens::thru_extra(extra, tok.span),
            )
        });
    object.boxed()
}

pub(crate) fn function_expr_parser<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let function_expr = kind_is(&TokenKind::KwFunction)
        .then(function_head(ctx, self_expr.clone(), false))
        .then(
            super::postfix::push_block(crate::parser::program::BlockKind::Function)
                .ignore_then(block_body(ctx, stmt_b.clone())),
        )
        .then_ignore(super::postfix::pop_block())
        .map_with(
            |((tok, head), (body, close_span)): (
                (Tok<'_>, super::decl::FunctionHead),
                (Vec<crate::ast::Stmt>, crate::lexer::Span),
            ),
             extra| {
                Expr::new(
                    ExprKind::Function(Box::new(FunctionDef {
                        attrs: Vec::new(),
                        metadata: Vec::new(),
                        name: head.name,
                        name_span: head.name_span,
                        sig: head.sig,
                        body: Some(body),
                        close_span: Some(close_span),
                        is_getter: head.getter,
                        is_setter: head.setter,
                        span: tok.span,
                    })),
                    super::tokens::thru_extra(extra, tok.span),
                )
            },
        );
    function_expr.boxed()
}
