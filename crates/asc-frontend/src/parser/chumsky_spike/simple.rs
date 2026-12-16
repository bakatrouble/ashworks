//! Spike simple statements (mirrors the hand parser's remaining
//! `stmt.rs` productions: jumps, throw, with, use, super-call,
//! import/include/namespace directives, labels, expression
//! statements).

use super::control::paren_expr;
use super::decl::pragma_item;
use super::error::SpikeError;
use super::postfix::args_parser;
use super::tokens::{
    BP, Ctx, choice_bp, expect_insert, ident_text, ident_tok, kind_is, peek_if, peek_kind,
    separated1, terminator,
};

use super::types::dotted_name;
use crate::ast::{Expr, ExprKind, Import, Stmt};
use crate::lexer::{Span, Token, TokenKind};
use chumsky::prelude::*;

/// Span just past a statement keyword (the reference's debug position for
/// jumps, mirrors `parse_stmt::keyword_end`).
fn keyword_end(start: Span, keyword: &str) -> Span {
    Span {
        offset: start.offset + keyword.len(),
        len: 0,
        line: start.line,
        column: start.column + u32::try_from(keyword.len()).unwrap_or(0),
    }
}

pub(crate) fn return_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let value = peek_if("value", |t| {
        !matches!(t.kind, TokenKind::Semi | TokenKind::RBrace) && !t.newline_before
    })
    .ignore_then(expr)
    .or_not();
    kind_is(&TokenKind::KwReturn)
        .then(value)
        .then_ignore(terminator(ctx))
        .map(|(tok, expr)| Stmt::Return {
            expr,
            span: keyword_end(tok.span, "return"),
        })
        .boxed()
}

pub(crate) fn jump_stmt<'a>(ctx: &Ctx, is_break: bool) -> BP<'a, Stmt> {
    let kw = if is_break {
        kind_is(&TokenKind::KwBreak)
    } else {
        kind_is(&TokenKind::KwContinue)
    };
    let label = peek_if("identifier", |t| {
        matches!(t.kind, TokenKind::Ident(_)) && !t.newline_before
    })
    .ignore_then(ident_tok())
    .or_not()
    .map(|o| o.map(|tok| ident_text(&tok)));
    kw.then(label)
        .then_ignore(terminator(ctx))
        .map(move |(tok, label)| {
            if is_break {
                Stmt::Break {
                    label,
                    span: keyword_end(tok.span, "break"),
                }
            } else {
                Stmt::Continue {
                    label,
                    span: keyword_end(tok.span, "continue"),
                }
            }
        })
        .boxed()
}

pub(crate) fn throw_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwThrow)
        .ignore_then(expr)
        .then_ignore(terminator(ctx))
        .map(Stmt::Throw)
        .boxed()
}

pub(crate) fn with_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwWith)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b)
        .map(|(target, body)| Stmt::With {
            target,
            body: Box::new(body),
        })
        .boxed()
}

pub(crate) fn use_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    let pragma_form = kind_is(&TokenKind::KwUse)
        .ignore_then(separated1(pragma_item(), pragma_item()))
        .then_ignore(terminator(ctx))
        .map(Stmt::UsePragma);
    let with_use_namespace = kind_is(&TokenKind::KwUse)
        .ignore_then(kind_is(&TokenKind::KwNamespace))
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(path, _last_dot, start)| Stmt::UseNamespace {
            name: path,
            span: start,
        });
    choice_bp![with_use_namespace.boxed(), pragma_form.boxed(),]
}

pub(crate) fn super_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwSuper)
        .then(peek_kind(&TokenKind::LParen))
        .then_ignore(kind_is(&TokenKind::LParen))
        .then(args_parser(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(terminator(ctx))
        .map(|((tok, ()), args)| Stmt::SuperCall {
            args,
            span: tok.span,
        })
        .boxed()
}

pub(crate) fn import_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwImport)
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(path, last_dot, start)| {
            Stmt::Import(Import {
                path,
                span: start,
                last_dot,
            })
        })
        .boxed()
}

pub(crate) fn include_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    let path = super::tokens::any_tok().try_map(|tok, span| match &tok.kind {
        TokenKind::Str(s) => Ok(s.clone()),
        other => Err(SpikeError::at(
            span,
            format!("expected string, found {other}"),
        )),
    });
    kind_is(&TokenKind::KwInclude)
        .ignore_then(path)
        .then_ignore(terminator(ctx))
        .map(Stmt::Include)
        .boxed()
}

pub(crate) fn namespace_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwNamespace)
        .ignore_then(namespace_body(ctx, expr, false))
        .boxed()
}

/// Namespace definition body after the keyword (`name[= value];`;
/// `config namespace` takes no value in production — the spike
/// accepts the same optional value shape for both spellings).
pub(crate) fn namespace_body<'a>(ctx: &Ctx, expr: BP<'a, Expr>, is_config: bool) -> BP<'a, Stmt> {
    let value = kind_is(&TokenKind::Assign).ignore_then(expr).or_not();
    ident_tok()
        .then(value)
        .then_ignore(terminator(ctx))
        .map_with(move |(name_tok, value), extra| {
            let name = ident_text(&name_tok);
            if is_config {
                // In-source `config namespace` joins the config
                // set for later reads (mirrors the hand parser).
                extra.state().extra_config_ns.push(name.clone());
            }
            Stmt::NamespaceDef {
                attrs: Vec::new(),
                metadata: Vec::new(),
                name,
                name_span: Some(name_tok.span),
                value,
                is_config,
                span: name_tok.span,
            }
        })
        .boxed()
}

pub(crate) fn default_xml_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let xml_word = super::tokens::any_tok().try_map(|tok, span| match &tok.kind {
        TokenKind::Ident(s) if s == "xml" => Ok(()),
        other => Err(SpikeError::at(
            span,
            format!("expected `xml`, found {other}"),
        )),
    });
    kind_is(&TokenKind::KwDefault)
        .ignore_then(xml_word)
        .then_ignore(expect_insert(ctx, TokenKind::KwNamespace))
        .then_ignore(expect_insert(ctx, TokenKind::Assign))
        .ignore_then(expr)
        .then_ignore(terminator(ctx))
        .map(Stmt::DefaultXmlNamespace)
        .boxed()
}

pub(crate) fn labeled_stmt<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let _ = ctx;
    ident_tok()
        .then_ignore(peek_kind(&TokenKind::Colon))
        .then_ignore(kind_is(&TokenKind::Colon))
        .then(stmt_b)
        .map(|(tok, body)| Stmt::Labeled {
            label: ident_text(&tok),
            body: Box::new(body),
        })
        .boxed()
}

pub(crate) fn expr_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    let recovery = peek_if("expression", |t| t.kind.keyword_text().is_none())
        .ignore_then(super::postfix::recover_to_ident(expr.clone()));
    let expr = super::decl::committed_expr(
        ctx,
        expr.recover_with(chumsky::recovery::via_parser(recovery))
            .boxed(),
    );
    let term = terminator(ctx);
    custom::<_, &[Token], (Expr, Option<usize>), super::tokens::SpikeExtra>(move |inp| {
        let expr = inp.parse(expr.clone())?;
        let next = super::tokens::peek_map(inp, |t| {
            (
                t.span.offset,
                t.newline_before,
                matches!(t.kind, TokenKind::Semi | TokenKind::RBrace),
            )
        });
        let prior_error = inp.state().recovered_error;
        let attr_like = matches!(
            expr.kind,
            ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. }
        );
        if prior_error && matches!(next, Some((_, false, false))) && attr_like {
            Ok((expr, None))
        } else if prior_error && matches!(next, Some((_, false, false))) {
            let idx = super::tokens::cursor_index(inp);
            while super::tokens::peek_map(inp, |t| !matches!(t.kind, TokenKind::RBrace))
                .unwrap_or(false)
            {
                super::tokens::take_next(inp);
            }
            if super::tokens::peek_map(inp, |_| ()).is_some() {
                super::tokens::take_next(inp);
            } else {
                let mut close =
                    super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).clone();
                close.kind = TokenKind::RBrace;
                inp.state().pending.push(close);
            }
            Ok((expr, Some(idx)))
        } else {
            inp.parse(term.clone())?;
            Ok((expr, None))
        }
    })
    .validate(|(expr, idx), _, emit| {
        if let Some(idx) = idx {
            emit.emit(SpikeError::expecting(
                SimpleSpan::from(idx..idx),
                "rightbrace",
            ));
        }
        Stmt::Expr(expr)
    })
    .boxed()
}
