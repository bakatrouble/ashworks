//! Composite primary expressions: object literals and function literals.

use super::decl::function_head;
use super::error::SpikeError;
use super::stmt::block_body;
use super::tokens::{BP, Ctx, Tok, expect_insert, kind_is};
use crate::ast::{Expr, ExprKind, FunctionDef, ObjectKey};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

pub(crate) fn object_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    // Field loop with config-attribute prefixes (`{ns::flag y: v}`
    // drops the field past index 0 when falsy — mirrors the hand
    // `parse_object_literal`). Keys take `expect_ident` recovery
    // (identifier diagnostic + skip-to-identifier adopt), the colon
    // takes `expect` skip recovery, and a missing value takes
    // missing-operand recovery (`Parser.java:1834-1884`).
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
                let src = super::tokens::state_ctx(inp.state()).src.clone();
                let key = match super::tokens::peek_map(inp, |t| t.kind.clone()) {
                    Some(TokenKind::Str(span)) => {
                        super::tokens::take_next(inp);
                        ObjectKey::Str(
                            crate::lexer::string::decode_string_escapes(span.text(&src))
                                .into_owned(),
                        )
                    }
                    Some(TokenKind::Number(span)) => {
                        super::tokens::take_next(inp);
                        ObjectKey::Num(span.text(&src).to_string())
                    }
                    Some(TokenKind::Ident(s)) => {
                        super::tokens::take_next(inp);
                        ObjectKey::Ident(s)
                    }
                    _ => {
                        let idx = super::tokens::cursor_index(inp);
                        super::tokens::emit_now(
                            inp,
                            SpikeError::expecting(SimpleSpan::from(idx..idx), "identifier"),
                        );
                        let adopted = super::tokens::skip_to_match(
                            inp,
                            &TokenKind::Ident(flex_ids::Symbol::empty()),
                        );
                        ObjectKey::Ident(adopted.map_or_else(flex_ids::Symbol::empty, |tok| {
                            super::tokens::ident_text(&tok)
                        }))
                    }
                };
                super::tokens::expect_skip(inp, &TokenKind::Colon);
                let save = inp.save();
                let value = match inp.parse(self_expr.clone()) {
                    Ok(v) => v,
                    Err(e) => {
                        // Rewind the failed attempt (the leaf dispatch
                        // consumed the offending token), then mirror
                        // `missing_primary_operand` from the value start.
                        inp.rewind(save);
                        super::tokens::emit_now(inp, e);
                        let _ = super::tokens::skip_to_match(
                            inp,
                            &TokenKind::Ident(flex_ids::Symbol::empty()),
                        );
                        let span = super::tokens::peek_span(inp);
                        Expr::new(ExprKind::Ident(flex_ids::Symbol::empty()), span)
                    }
                };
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
            super::postfix::push_block(crate::parser::chumsky::tokens::BlockKind::Function)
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
                        id: crate::ast::UNNUMBERED_NODE,
                        attrs: crate::ast::Attrs::default(),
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
