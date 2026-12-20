//! Spike simple statements (mirrors the hand parser's remaining
//! `stmt.rs` productions: jumps, throw, with, use, super-call,
//! import/include/namespace directives, labels, expression
//! statements).

use super::control::paren_expr;

use super::decl::pragma_item;
pub(crate) use super::directives::{default_xml_stmt, include_stmt};
use super::error::SpikeError;
use super::postfix::args_parser;
use super::tokens::{
    BP, Ctx, choice_bp, expect_insert, ident_text, ident_tok, kind_is, peek_if, peek_kind,
    separated1, terminator,
};

use super::types::dotted_name;
use crate::ast::StmtKind;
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
        .map(|(tok, expr)| {
            Stmt::new(StmtKind::Return {
                expr,
                span: keyword_end(tok.span, "return"),
            })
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
                Stmt::new(StmtKind::Break {
                    label,
                    span: keyword_end(tok.span, "break"),
                })
            } else {
                Stmt::new(StmtKind::Continue {
                    label,
                    span: keyword_end(tok.span, "continue"),
                })
            }
        })
        .boxed()
}

pub(crate) fn throw_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwThrow)
        .ignore_then(expr)
        .then_ignore(terminator(ctx))
        .map(|e| Stmt::new(StmtKind::Throw(e)))
        .boxed()
}

pub(crate) fn with_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwWith)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b)
        .map(|(target, body)| {
            Stmt::new(StmtKind::With {
                target,
                body: Box::new(body),
            })
        })
        .boxed()
}

pub(crate) fn use_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    let pragma_form = kind_is(&TokenKind::KwUse)
        .ignore_then(separated1(pragma_item(), pragma_item()))
        .then_ignore(terminator(ctx))
        .map(|items| Stmt::new(StmtKind::UsePragma(items)));
    let with_use_namespace = kind_is(&TokenKind::KwUse)
        .ignore_then(kind_is(&TokenKind::KwNamespace))
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(segments, _last_dot, start)| {
            let joined: Vec<&str> = segments.iter().map(|s| s.as_str()).collect();
            Stmt::new(StmtKind::UseNamespace {
                name: ash_ids::Symbol::intern(&joined.join(".")),
                span: start,
            })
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
        .map(|((tok, ()), args)| {
            Stmt::new(StmtKind::SuperCall {
                args,
                span: tok.span,
            })
        })
        .boxed()
}

pub(crate) fn import_stmt<'a>(ctx: &Ctx) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwImport)
        .ignore_then(dotted_name(ctx))
        .then_ignore(terminator(ctx))
        .map(|(segments, last_dot, start)| {
            Stmt::new(StmtKind::Import(Import {
                id: crate::ast::UNNUMBERED_NODE,
                path: crate::ast::ImportPath::from_segments(&segments),
                span: start,
                last_dot,
            }))
        })
        .boxed()
}

pub(crate) fn namespace_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwNamespace)
        .ignore_then(namespace_body(ctx, expr, false))
        .boxed()
}

/// Namespace definition body after the keyword (`name[= value];`;
/// `config namespace` takes no value in production — the
/// chumsky parser accepts the same optional value shape for both spellings).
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
                extra.state().extra_config_ns.push(name);
            }
            Stmt::new(StmtKind::NamespaceDef {
                attrs: crate::ast::Attrs::default(),
                metadata: Vec::new(),
                name,
                name_span: Some(name_tok.span),
                value,
                is_config,
                span: name_tok.span,
            })
        })
        .boxed()
}

pub(crate) fn labeled_stmt<'a>(ctx: &Ctx, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let _ = ctx;
    ident_tok()
        .then_ignore(peek_kind(&TokenKind::Colon))
        .then_ignore(kind_is(&TokenKind::Colon))
        .then(stmt_b)
        .map(|(tok, body)| {
            Stmt::new(StmtKind::Labeled {
                label: ident_text(&tok),
                body: Box::new(body),
            })
        })
        .boxed()
}

/// Reference-like statement expressions (Java `isAttribute()` temps
/// plus array literals and parenthesized references): a stray `)`
/// or `]` after one reports `expecting identifier before …`.
fn reference_like(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Ident(_)
        | ExprKind::Qualified(_)
        | ExprKind::Member { .. }
        | ExprKind::Array(_) => true,
        ExprKind::Paren(items) if items.len() == 1 => reference_like(&items[0]),
        _ => false,
    }
}

/// Gated-path skip (`Parser.java:4378-4389`): consume to the next
/// `}` (consuming it), or re-inject a synthetic close at end of
/// input. Returns the diagnostic index (the pre-skip token).
fn finish_rbrace_skip<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], super::tokens::SpikeExtra>,
) -> usize {
    let idx = super::tokens::cursor_index(inp);
    while super::tokens::peek_map(inp, |t| !matches!(t.kind, TokenKind::RBrace)).unwrap_or(false) {
        super::tokens::take_next(inp);
    }
    if super::tokens::peek_map(inp, |_| ()).is_some() {
        super::tokens::take_next(inp);
    } else {
        let mut close = super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).clone();
        close.kind = TokenKind::RBrace;
        inp.state().pending.push(close);
    }
    idx
}

/// Stray-closer skip (`skiperror(SEMICOLON)`): consume to `;`
/// (consuming it), stopping at `{`/`}`/EOF with `{` re-injected
/// for the brace accounting. Returns the diagnostic index.
fn finish_stray_closer<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], super::tokens::SpikeExtra>,
) -> usize {
    let idx = super::tokens::cursor_index(inp);
    loop {
        match super::tokens::peek_map(inp, |t| t.kind.clone()) {
            Some(TokenKind::Semi) => {
                super::tokens::take_next(inp);
                break;
            }
            Some(TokenKind::LBrace | TokenKind::RBrace | TokenKind::Eof) | None => break,
            Some(_) => super::tokens::take_next(inp),
        }
    }
    if super::tokens::peek_map(inp, |t| matches!(t.kind, TokenKind::LBrace)).unwrap_or(false) {
        let token = inp.peek_ref().cloned();
        if let Some(token) = token {
            inp.state().pending.push(token);
        }
    }
    idx
}

pub(crate) fn expr_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let recovery = peek_if("expression", |t| t.kind.keyword_text().is_none())
        .ignore_then(super::postfix::recover_to_ident(expr.clone()));
    let expr = super::decl::committed_expr(
        ctx,
        expr.recover_with(chumsky::recovery::via_parser(recovery))
            .boxed(),
    );
    let term = terminator(ctx);
    custom::<_, &[Token], (Stmt, Option<(usize, &'static str)>), super::tokens::SpikeExtra>(
        move |inp| {
            let error_mark = inp.state().recovered_error;
            let expr = inp.parse(expr.clone())?;
            let error_changed = inp.state().recovered_error && !error_mark;
            let next = super::tokens::peek_map(inp, |t| {
                (
                    t.newline_before,
                    matches!(t.kind, TokenKind::Semi | TokenKind::RBrace),
                    matches!(t.kind, TokenKind::LBrace),
                    matches!(t.kind, TokenKind::Colon),
                    matches!(t.kind, TokenKind::RParen | TokenKind::RBracket),
                )
            });
            let prior_error = inp.state().recovered_error;
            let attr_like = matches!(
                expr.kind,
                ExprKind::Ident(_) | ExprKind::Qualified(_) | ExprKind::Member { .. }
            );
            // Java `parseLabeledOrExpressionStatement`
            // (`Parser.java:3476-3493`): a colon after a non-identifier
            // expression parsed without errors is the Label error; the
            // substatement then parses as the labeled body.
            if matches!(next, Some((_, _, _, true, _)))
                && !error_changed
                && !matches!(expr.kind, ExprKind::Ident(_))
            {
                let idx = super::tokens::cursor_index(inp);
                inp.state().config_errors.push(SpikeError::text(
                    SimpleSpan::from(idx..idx),
                    "Label must be a simple identifier.".to_string(),
                ));
                super::tokens::take_next(inp); // `:`
                let body = inp.parse(stmt_b.clone())?;
                return Ok((
                    Stmt::new(StmtKind::Labeled {
                        label: ash_ids::Symbol::empty(),
                        body: Box::new(body),
                    }),
                    None,
                ));
            }
            // Attribute-like temp before `{`: no terminator check
            // (`Parser.java:4324`, `:4378-4389` default branch).
            if attr_like && matches!(next, Some((_, _, true, _, _))) {
                return Ok((Stmt::new(StmtKind::Expr(expr)), None));
            }
            if prior_error && matches!(next, Some((false, false, _, _, _))) && attr_like {
                Ok((Stmt::new(StmtKind::Expr(expr)), None))
            } else if prior_error && matches!(next, Some((false, false, _, _, _))) {
                let idx = finish_rbrace_skip(inp);
                Ok((Stmt::new(StmtKind::Expr(expr)), Some((idx, "rightbrace"))))
            } else if reference_like(&expr) && matches!(next, Some((false, _, _, _, true))) {
                let idx = finish_stray_closer(inp);
                Ok((Stmt::new(StmtKind::Expr(expr)), Some((idx, "identifier"))))
            } else {
                inp.parse(term.clone())?;
                Ok((Stmt::new(StmtKind::Expr(expr)), None))
            }
        },
    )
    .validate(|(stmt, err), _, emit| {
        if let Some((idx, word)) = err {
            emit.emit(SpikeError::expecting(SimpleSpan::from(idx..idx), word));
        }
        stmt
    })
    .boxed()
}
