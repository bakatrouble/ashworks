//! Composite primary expressions: object literals and function literals.

use super::decl::function_head;
use super::error::SpikeError;
use super::stmt::block_body;
use super::tokens::{BP, Ctx, Tok, expect_insert, kind_is};
use crate::ast::{Expr, ExprKind, FunctionDef, ObjectKey};
use crate::lexer::{Token, TokenKind};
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
    // Field loop with config-attribute prefixes (`{ns::flag y: v}`
    // drops the field past index 0 when falsy — mirrors the hand
    // `parse_object_literal`). Commit after `{`: a bad first key
    // fails with the key diagnostic (furthest-start merge then
    // prefers it over the leaf dispatch at `{`).
    let key_b = key.clone();
    let colon = expect_insert(ctx, TokenKind::Colon);
    let fields =
        custom::<_, &[Token], Vec<(ObjectKey, Expr)>, super::tokens::SpikeExtra>(move |inp| {
            let mut fields: Vec<(ObjectKey, Expr)> = Vec::new();
            let mut index = 0_usize;
            loop {
                let at_end = super::tokens::peek_map(inp, |t| {
                    matches!(t.kind, TokenKind::RBrace | TokenKind::Eof)
                })
                .unwrap_or(true);
                if at_end {
                    break;
                }
                let include = super::config_stmt::take_config_arg_prefix(inp, index, |k| {
                    matches!(
                        k,
                        TokenKind::Ident(_) | TokenKind::Str(_) | TokenKind::Number(_)
                    )
                });
                let key = inp.parse(key_b.clone())?;
                inp.parse(colon.clone())?;
                let value = inp.parse(self_expr.clone())?;
                index += 1;
                if include {
                    fields.push((key, value));
                }
                let comma = super::tokens::peek_map(inp, |t| matches!(t.kind, TokenKind::Comma))
                    .unwrap_or(false);
                if !comma {
                    break;
                }
                super::tokens::take_next(inp);
            }
            Ok(fields)
        })
        .boxed();
    let object = kind_is(&TokenKind::LBrace)
        .then(fields)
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
