//! Spike control-flow statements (mirrors the hand parser's
//! `stmt.rs` if/while/do/for/switch/try productions).

use super::error::SpikeError;
use super::stmt::{braced_statements, stmt_list};
use super::tokens::{BP, Ctx, expect_insert, ident_text, kind_is, terminator};

use super::types::type_parser;

pub(crate) use super::for_stmt::for_stmt;
use crate::ast::{Case, Catch, Expr, Param, Stmt, StmtKind};
use crate::lexer::TokenKind;
use chumsky::prelude::*;

pub(crate) fn paren_expr<'a>(ctx: &Ctx, expr: BP<'a, Expr>) -> BP<'a, Expr> {
    // Condition positions take a full Expression in the
    // reference grammar, commas included (`while (a, b)` is a
    // ParenListExpressionNode): a comma-separated list folds to
    // a `Paren` node, a single expression stays bare.
    expect_insert(ctx, TokenKind::LParen)
        .ignore_then(
            expr.separated_by(kind_is(&TokenKind::Comma))
                .collect::<Vec<_>>()
                .map(|items| {
                    if items.len() == 1 {
                        items.into_iter().next().unwrap_or_else(|| {
                            Expr::new(
                                crate::ast::ExprKind::Error(String::new()),
                                crate::lexer::Span::default(),
                            )
                        })
                    } else {
                        let span = items
                            .first()
                            .map_or_else(crate::lexer::Span::default, |first| first.span);
                        Expr::new(crate::ast::ExprKind::Paren(items), span)
                    }
                }),
        )
        .boxed()
}

pub(crate) fn if_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let else_tail = kind_is(&TokenKind::KwElse)
        .ignore_then(stmt_b.clone())
        .or_not();
    kind_is(&TokenKind::KwIf)
        .ignore_then(paren_expr(ctx, expr.clone()))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b.clone())
        .then(else_tail)
        .map(|((cond, then_branch), else_branch)| {
            Stmt::new(StmtKind::If {
                cond,
                then_branch: Box::new(then_branch),
                else_branch: else_branch.map(Box::new),
            })
        })
        .boxed()
}

pub(crate) fn while_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwWhile)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(stmt_b)
        .map(|(cond, body)| {
            Stmt::new(StmtKind::While {
                cond,
                body: Box::new(body),
            })
        })
        .boxed()
}

pub(crate) fn do_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    kind_is(&TokenKind::KwDo)
        .ignore_then(stmt_b)
        .then(expect_insert(ctx, TokenKind::KwWhile))
        .then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(terminator(ctx))
        .map(|parts| {
            let ((body, _while_tok), cond) = parts;
            Stmt::new(StmtKind::DoWhile {
                body: Box::new(body),
                cond,
            })
        })
        .boxed()
}

pub(crate) fn switch_stmt<'a>(ctx: &Ctx, expr: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let case_body = stmt_list(
        ctx,
        stmt_b.clone(),
        &[TokenKind::KwCase, TokenKind::KwDefault, TokenKind::RBrace],
    );
    let case_alt = kind_is(&TokenKind::KwCase)
        .ignore_then(expr.clone())
        .then(expect_insert(ctx, TokenKind::Colon))
        .then(case_body.clone())
        .map(|((value, _colon), body)| Case {
            id: crate::ast::UNNUMBERED_NODE,
            value: Some(value),
            body,
        });
    let default_alt = kind_is(&TokenKind::KwDefault)
        .ignore_then(expect_insert(ctx, TokenKind::Colon))
        .ignore_then(case_body)
        .map(|body| Case {
            id: crate::ast::UNNUMBERED_NODE,
            value: None,
            body,
        });
    // Bad case head (mirrors `bad_case_head`, `Parser.java:3673-3678`):
    // neither `case` nor `default` is the CaseLabel diagnostic, then
    // skip to the switch close and `match(COLON)` cascades.
    let bad_head = custom::<_, &[crate::lexer::Token], Case, super::tokens::SpikeExtra>(|inp| {
        let idx = super::tokens::cursor_index(inp);
        let boundary = super::tokens::peek_map(inp, |t| {
            matches!(
                t.kind,
                TokenKind::KwCase | TokenKind::KwDefault | TokenKind::RBrace | TokenKind::Eof
            )
        })
        .unwrap_or(true);
        if boundary {
            return Err(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Expecting CaseLabel.".to_string(),
            ));
        }
        inp.state().config_errors.push(SpikeError::text(
            SimpleSpan::from(idx..idx),
            "Expecting CaseLabel.".to_string(),
        ));
        while let Some(kind) = super::tokens::peek_map(inp, |t| t.kind.clone()) {
            if matches!(kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            super::tokens::take_next(inp);
        }
        let colon_idx = super::tokens::cursor_index(inp);
        inp.state().config_errors.push(SpikeError::expecting(
            SimpleSpan::from(colon_idx..colon_idx),
            "colon",
        ));
        let span = super::tokens::tok_at(super::tokens::state_ctx(inp.state()), idx).span;
        Ok(Case {
            id: crate::ast::UNNUMBERED_NODE,
            value: Some(Expr::new(
                crate::ast::ExprKind::Ident(ash_ids::Symbol::empty()),
                span,
            )),
            body: Vec::new(),
        })
    });
    let cases = case_alt
        .or(default_alt)
        .or(bad_head)
        .repeated()
        .collect::<Vec<_>>();
    kind_is(&TokenKind::KwSwitch)
        .ignore_then(paren_expr(ctx, expr))
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then_ignore(expect_insert(ctx, TokenKind::LBrace))
        .then(cases)
        .then_ignore(expect_insert(ctx, TokenKind::RBrace))
        .map(|(scrutinee, cases)| Stmt::new(StmtKind::Switch { scrutinee, cases }))
        .boxed()
}

pub(crate) fn try_stmt<'a>(ctx: &Ctx, expr_b: BP<'a, Expr>, stmt_b: BP<'a, Stmt>) -> BP<'a, Stmt> {
    let catch_alt = kind_is(&TokenKind::KwCatch)
        .ignore_then(expect_insert(ctx, TokenKind::LParen))
        .then(expect_insert(
            ctx,
            TokenKind::Ident(ash_ids::Symbol::empty()),
        ))
        .then(
            kind_is(&TokenKind::Colon)
                .ignore_then(type_parser(ctx, true))
                .or_not(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .then(braced_statements(ctx, stmt_b.clone()))
        .map(|parts| {
            let (((_lparen, name_tok), ty), (body, _close)) = parts;
            Catch {
                id: crate::ast::UNNUMBERED_NODE,
                param: Param {
                    id: crate::ast::UNNUMBERED_NODE,
                    name: ident_text(&name_tok),
                    span: name_tok.span,
                    ty,
                    default: None,
                    rest: false,
                },
                body: Box::new(Stmt::new(StmtKind::Block(body))),
            }
        });
    let finally_alt = kind_is(&TokenKind::KwFinally)
        .ignore_then(braced_statements(ctx, stmt_b.clone()))
        .map(|(stmts, _close)| Box::new(Stmt::new(StmtKind::Block(stmts))));
    let catches_p = catch_alt.repeated().collect::<Vec<_>>().boxed();
    let finally_p = finally_alt.or_not().boxed();
    let body_p = braced_statements(ctx, stmt_b).boxed();
    // Naked-try recovery (mirrors `recover_try_cascade`): the missing
    // catch/finally diagnostic, then the following expression is
    // parsed as try-block content and a terminating `;` raises the
    // rightbrace cascade. Non-recovery parses keep the single error
    // (the driver keeps the first diagnostic either way).
    custom::<_, &[crate::lexer::Token], Stmt, super::tokens::SpikeExtra>(move |inp| {
        inp.parse(kind_is(&TokenKind::KwTry))?;
        let (stmts, _close) = inp.parse(body_p.clone())?;
        let catches = inp.parse(catches_p.clone())?;
        let finally = inp.parse(finally_p.clone())?;
        if catches.is_empty() && finally.is_none() {
            let idx = super::tokens::cursor_index(inp);
            inp.state().config_errors.push(SpikeError::text(
                SimpleSpan::from(idx..idx),
                "Syntax error: expecting a catch or a finally clause.".to_string(),
            ));
            match super::tokens::peek_map(inp, |t| t.kind.clone()) {
                Some(TokenKind::RBrace | TokenKind::Eof) | None => {}
                Some(TokenKind::Semi) => {
                    let semi_idx = super::tokens::cursor_index(inp);
                    inp.state().config_errors.push(SpikeError::text(
                        SimpleSpan::from(semi_idx..semi_idx),
                        "Syntax error: expecting rightbrace before semicolon.".to_string(),
                    ));
                    super::tokens::take_next(inp);
                }
                Some(_) => match inp.parse(expr_b.clone()) {
                    Ok(_) => {
                        if super::tokens::peek_map(inp, |t| matches!(t.kind, TokenKind::Semi))
                            .unwrap_or(false)
                        {
                            let semi_idx = super::tokens::cursor_index(inp);
                            inp.state().config_errors.push(SpikeError::text(
                                SimpleSpan::from(semi_idx..semi_idx),
                                "Syntax error: expecting rightbrace before semicolon.".to_string(),
                            ));
                            super::tokens::take_next(inp);
                        }
                    }
                    Err(e) => {
                        let pe = e.to_parse_error(super::tokens::state_ctx(inp.state()));
                        inp.state()
                            .config_errors
                            .push(SpikeError::text(SimpleSpan::from(idx..idx), pe.message));
                    }
                },
            }
        }
        Ok(Stmt::new(StmtKind::Try {
            body: Box::new(Stmt::new(StmtKind::Block(stmts))),
            catches,
            finally,
        }))
    })
    .boxed()
}
