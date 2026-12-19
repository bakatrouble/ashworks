//! Control-flow statements: if/for/while/with/try/switch and
//! the timeline statements `ifFrameLoaded`/`tellTarget`.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/statement.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): chumsky translation;
//! span constructions follow upstream (inner productions start at
//! `(`, the statement wrapper re-encompasses from the keyword).
//! Switch duplicate-`default` and try_catch_all-then-more-catches
//! (upstream loop-state errors) are fold errors here.

use super::decl::declaration_list;
use super::expr::separated0;
use super::recover::stmt_list;
use super::{BP, comma_sep, ident_tok, kw, seps, tok};
use crate::ast::{Catch, Expr, ForCondition, Statement, StatementKind, SwitchElement, TryCatch};
use crate::span::{Span, Spanned};
use crate::tokens::{Keyword, TokenKind};
use chumsky::prelude::*;

/// `( expr )` returning the token pair spans' inner expression.
fn paren_expr<'a>(expr: BP<'a, Expr<'a>>) -> BP<'a, Expr<'a>> {
    tok(TokenKind::OpenParen)
        .ignore_then(expr)
        .then_ignore(tok(TokenKind::CloseParen))
        .boxed()
}

/// `if (c) stmt [else stmt]` (upstream `if_else`; semicolons
/// after the yes-branch are swallowed before `else`).
pub(crate) fn if_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    kw(Keyword::If)
        .then(paren_expr(expr.clone()))
        .then(stmt.clone())
        .then(
            tok(TokenKind::Semicolon)
                .repeated()
                .collect::<Vec<_>>()
                .ignore_then(empty::<_, crate::parser::Extra<'_>>()),
        )
        .then(kw(Keyword::Else).ignore_then(stmt.clone()).or_not())
        .map(|((((kw_tok, condition), yes), _semis), no)| {
            let end = no.as_ref().map_or(yes.span, |n| n.span);
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::If {
                    condition,
                    yes: Box::new(yes),
                    no: no.map(Box::new),
                },
            )
        })
        .boxed()
}

/// `while (c) stmt` (upstream `while_loop`).
pub(crate) fn while_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    kw(Keyword::While)
        .then(paren_expr(expr))
        .then(stmt)
        .map(|((kw_tok, condition), body)| {
            let end = body.span;
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::While {
                    condition,
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// `with (target) stmt` (upstream `with`).
pub(crate) fn with_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    kw(Keyword::With)
        .then(paren_expr(expr))
        .then(stmt)
        .map(|((kw_tok, target), body)| {
            let end = body.span;
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::With {
                    target,
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// `for (…) stmt` in both upstream forms (upstream `for_loop`):
/// enumerate (`for [(var)] name in expr`) tried first, then the
/// classic `(init; conds; updates)` triple.
pub(crate) fn for_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    let enumerate = kw(Keyword::Var)
        .or_not()
        .then(ident_tok())
        .then_ignore(kw(Keyword::In))
        .then(expr.clone())
        .map(|((var_kw, name), object)| ForCondition::Enumerate {
            variable: name.raw,
            declare: var_kw.is_some(),
            object,
        })
        .boxed();
    let classic_init_expr = expr
        .clone()
        .map(|e| Statement::new(e.span, StatementKind::Expr(e)));
    let classic_init_decl = kw(Keyword::Var)
        .ignore_then(declaration_list(expr.clone()))
        .map(|decls| {
            let span = Span::encompassing(
                decls.first().map_or(Span::default(), |d| d.span),
                decls.last().map_or(Span::default(), |d| d.span),
            );
            Statement::new(span, StatementKind::Declare(decls))
        });
    let classic = classic_init_expr
        .clone()
        .or(classic_init_decl)
        .or_not()
        .then_ignore(tok(TokenKind::Semicolon))
        .then(separated0(expr.clone(), comma_sep()))
        .then_ignore(tok(TokenKind::Semicolon))
        .then(separated0(expr.clone(), comma_sep()))
        .map(|((init, conds), updates)| ForCondition::Classic {
            initialize: init.map(Box::new),
            condition: conds,
            update: updates,
        })
        .boxed();
    kw(Keyword::For)
        .then_ignore(tok(TokenKind::OpenParen))
        .then(enumerate.clone().or(classic))
        .then_ignore(tok(TokenKind::CloseParen))
        .then(stmt)
        .map(|((kw_tok, condition), body)| {
            let end = body.span;
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::ForIn {
                    condition,
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// `ifFrameLoaded [(scene,) frame] stmt` (upstream
/// `if_frame_loaded`): two-expression form is scene-first.
pub(crate) fn if_frame_loaded_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    let two = expr
        .clone()
        .then_ignore(tok(TokenKind::Comma))
        .then(expr.clone())
        .map(|(scene, frame)| (Some(scene), frame));
    let one = expr.clone().map(|frame| (None, frame));
    kw(Keyword::IfFrameLoaded)
        .then_ignore(tok(TokenKind::OpenParen))
        .then(two.clone().or(one))
        .then_ignore(tok(TokenKind::CloseParen))
        .then(stmt)
        .map(|((kw_tok, (scene, frame)), body)| {
            let end = body.span;
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::WaitForFrame {
                    frame,
                    scene,
                    if_loaded: Box::new(body),
                },
            )
        })
        .boxed()
}

/// `tellTarget (target) [stmt]` (upstream `tell_target`): a
/// missing body becomes an empty block at the `)` span.
pub(crate) fn tell_target_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    kw(Keyword::TellTarget)
        .then_ignore(tok(TokenKind::OpenParen))
        .then(expr)
        .then(tok(TokenKind::CloseParen))
        .then(stmt.or_not())
        .map(|(((kw_tok, target), paren_end), body)| {
            let body = body
                .unwrap_or_else(|| Statement::new(paren_end.span, StatementKind::Block(vec![])));
            let end = body.span;
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::TellTarget {
                    target,
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// One catch clause step (upstream `try_catch_finally` loop arm).
enum CatchStep<'a> {
    Typed(Spanned<&'a str>, Catch<'a>),
    CatchAll(Catch<'a>),
}

/// `try { … } catch [(name)] { … }* [finally { … }]`
/// (upstream `try_catch_finally`): typed catches first, then an
/// optional catch-all (after which upstream stops parsing
/// catches), then optional finally.
pub(crate) fn try_stmt<'a>(stmt: BP<'a, Statement<'a>>) -> BP<'a, Statement<'a>> {
    let catch = kw(Keyword::Catch)
        .ignore_then(tok(TokenKind::OpenParen))
        .then(ident_tok())
        .then(super::expr::type_name().or_not())
        .then_ignore(tok(TokenKind::CloseParen))
        .then_ignore(tok(TokenKind::OpenBrace))
        .then(stmt_list(stmt.clone(), true))
        .then(tok(TokenKind::CloseBrace))
        .map(|((((_open, name), type_name), body), close)| {
            let catch = Catch {
                name: Spanned::new(name.span, name.raw),
                body,
            };
            let step = match type_name {
                Some(type_name) => CatchStep::Typed(type_name, catch),
                None => CatchStep::CatchAll(catch),
            };
            (step, close.span)
        })
        .boxed();
    let finally = kw(Keyword::Finally)
        .ignore_then(tok(TokenKind::OpenBrace))
        .then(stmt_list(stmt.clone(), true))
        .then(tok(TokenKind::CloseBrace))
        .map(|((_open, body), close)| (body, close.span))
        .or_not();
    kw(Keyword::Try)
        .then_ignore(tok(TokenKind::OpenBrace))
        .then(stmt_list(stmt, true))
        .then(tok(TokenKind::CloseBrace))
        .then(catch.repeated().collect::<Vec<_>>())
        .then(finally)
        .try_map(
            |((((kw_tok, try_body), try_close), catches), finally), span| {
                let mut typed_catches: Vec<(Spanned<&'a str>, Catch<'a>)> = vec![];
                let mut catch_all: Option<Catch<'a>> = None;
                let mut end = try_close.span;
                for (step, close_span) in catches {
                    end = close_span;
                    match step {
                        CatchStep::Typed(type_name, catch) => {
                            typed_catches.push((type_name, catch));
                        }
                        CatchStep::CatchAll(catch) => {
                            if catch_all.is_some() {
                                return Err(Rich::custom(span, "multiple catch-all clauses"));
                            }
                            catch_all = Some(catch);
                        }
                    }
                }
                let finally_body = match finally {
                    Some((body, close_span)) => {
                        end = close_span;
                        body
                    }
                    None => vec![],
                };
                Ok(Statement::new(
                    Span::encompassing(kw_tok.span, end),
                    StatementKind::Try(TryCatch {
                        try_body,
                        typed_catches,
                        catch_all,
                        finally: finally_body,
                    }),
                ))
            },
        )
        .boxed()
}

/// `switch (target) { case/default/statement* }` (upstream
/// `switch`): flat element stream; a second `default` is a
/// parse error upstream (loop guard) and here.
pub(crate) fn switch_stmt<'a>(
    expr: BP<'a, Expr<'a>>,
    stmt: BP<'a, Statement<'a>>,
) -> BP<'a, Statement<'a>> {
    let case = kw(Keyword::Case)
        .ignore_then(expr.clone())
        .then_ignore(tok(TokenKind::Colon))
        .map(SwitchElement::Case)
        .boxed();
    let default = kw(Keyword::Default)
        .then_ignore(tok(TokenKind::Colon))
        .map(|_| SwitchElement::Default)
        .boxed();
    let elem = seps()
        .ignore_then(
            case.clone()
                .or(default)
                .or(stmt.clone().map(|s| SwitchElement::Statement(Box::new(s)))),
        )
        .boxed();
    kw(Keyword::Switch)
        .then(paren_expr(expr))
        .then_ignore(tok(TokenKind::OpenBrace))
        .then(elem.repeated().collect::<Vec<_>>())
        .then_ignore(seps())
        .then(tok(TokenKind::CloseBrace))
        .try_map(|(((kw_tok, target), elements), close), span| {
            let mut has_default = false;
            for element in &elements {
                if matches!(element, SwitchElement::Default) {
                    if has_default {
                        return Err(Rich::custom(span, "duplicate default in switch"));
                    }
                    has_default = true;
                }
            }
            Ok(Statement::new(
                Span::encompassing(kw_tok.span, close.span),
                StatementKind::Switch { target, elements },
            ))
        })
        .boxed()
}
