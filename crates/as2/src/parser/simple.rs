//! Simple statements and declarations not in `control.rs`:
//! var/return/throw/break/continue, import/include, blocks,
//! inline pcode, and the additions (`do…while`,
//! timeline handlers, intrinsic classes).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/statement.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: chumsky translation;
//! `do…while`, `intrinsic`, and `on(…)`/`onClipEvent(…)` timeline
//! handlers added (design §7 gap fixes). Timeline-handler events
//! must be bare identifiers; anything else is a loud parse error
//! (upstream silently miscompiled these constructs as call+block).

use super::class::{class_definition, class_statement};
use super::decl::{declaration_list, import_parser, interface_definition};
use super::expr::expr_list;
use super::recover::stmt_list;
use super::{BP, ident_is, ident_tok, kind_is, kw, skip_nl, tok};
use crate::ast::{Expr, Statement, StatementKind};
use crate::span::{Span, Spanned};
use crate::tokens::{Keyword, Token, TokenKind};
use chumsky::prelude::*;

/// `var …;` declaration statement (upstream `Declare` arm).
pub(crate) fn var_stmt(expr: BP<'_, Expr>) -> BP<'_, Statement> {
    kw(Keyword::Var)
        .then(declaration_list(expr))
        .map(|(kw_tok, decls)| {
            let end = decls.last().map_or(kw_tok.span, |d| d.span);
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::Declare(decls),
            )
        })
        .boxed()
}

/// `return [values]` (upstream `Return` arm): parenthesized form
/// is an expression list (no `Parenthesis` node), tried first.
pub(crate) fn return_stmt(expr: BP<'_, Expr>) -> BP<'_, Statement> {
    let paren_values = tok(TokenKind::OpenParen)
        .ignore_then(expr_list(expr.clone()))
        .then_ignore(tok(TokenKind::CloseParen));
    let values = paren_values.or(expr
        .clone()
        .map(|e| vec![e])
        .or_not()
        .map(Option::unwrap_or_default));
    kw(Keyword::Return)
        .then(values)
        .map(|(kw_tok, values)| {
            let end = values.last().map_or(kw_tok.span, |v| v.span);
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::Return(values),
            )
        })
        .boxed()
}

/// `throw values` (upstream `Throw` arm): parenthesized form's
/// span ends at the closing paren.
pub(crate) fn throw_stmt(expr: BP<'_, Expr>) -> BP<'_, Statement> {
    let paren_form = tok(TokenKind::OpenParen)
        .ignore_then(expr_list(expr.clone()))
        .then(tok(TokenKind::CloseParen))
        .map(|(values, close)| (values, Some(close.span)));
    let bare_form = expr_list(expr).map(|values| (values, None));
    kw(Keyword::Throw)
        .then(paren_form.or(bare_form))
        .map(|(kw_tok, (values, paren_end))| {
            let end = paren_end.unwrap_or_else(|| values.last().map_or(kw_tok.span, |v| v.span));
            Statement::new(
                Span::encompassing(kw_tok.span, end),
                StatementKind::Throw(values),
            )
        })
        .boxed()
}

/// Optional break/continue label: an identifier token
/// immediately after the keyword (no newline token between, so
/// `break` on its own line stays unlabeled).
fn jump_label<'a>() -> BP<'a, Option<Token<'a>>> {
    kind_is(TokenKind::Identifier).or_not().boxed()
}

fn jump_stmt<'a>(keyword: Keyword, make: fn(Option<String>) -> StatementKind) -> BP<'a, Statement> {
    kw(keyword)
        .then(jump_label())
        .map(move |(kw_tok, label)| {
            let (span, label) = match label {
                Some(t) => (
                    Span::encompassing(kw_tok.span, t.span),
                    Some(t.raw.to_owned()),
                ),
                None => (kw_tok.span, None),
            };
            Statement::new(span, make(label))
        })
        .boxed()
}

/// `break [label]` (upstream arm: keyword span; label addition).
pub(crate) fn break_stmt<'a>() -> BP<'a, Statement> {
    jump_stmt(Keyword::Break, StatementKind::Break)
}

pub(crate) fn continue_stmt<'a>() -> BP<'a, Statement> {
    jump_stmt(Keyword::Continue, StatementKind::Continue)
}

/// `label: stmt` (addition): decompiler loop labels and source
/// labels. Tried only before the expression fallback, so
/// identifier-led statements still parse as expressions.
pub(crate) fn labeled_stmt(stmt: BP<'_, Statement>) -> BP<'_, Statement> {
    ident_tok()
        .then_ignore(tok(TokenKind::Colon))
        .then(stmt)
        .map(|(label_tok, body)| {
            let span = Span::encompassing(label_tok.span, body.span);
            Statement::new(
                span,
                StatementKind::Labeled {
                    label: label_tok.raw.to_owned(),
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// `import a.b.C;` (upstream `Import` arm).
pub(crate) fn import_stmt<'a>() -> BP<'a, Statement> {
    kw(Keyword::Import)
        .then(import_parser())
        .map(|(kw_tok, import)| {
            Statement::new(
                Span::encompassing(kw_tok.span, import.span),
                StatementKind::Import(import.value),
            )
        })
        .boxed()
}

/// String literal token → unescaped value + token span (upstream
/// `parser::string` shape for `#include` paths).
fn include_string<'a>() -> BP<'a, Spanned<String>> {
    skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(|t: Token<'a>, span| {
                if matches!(t.kind, TokenKind::String(_)) {
                    Ok(Spanned::new(t.span, super::expr::unescape_string(t.raw)))
                } else {
                    Err(Rich::custom(span, "expected string"))
                }
            }),
        )
        .boxed()
}

/// `#include "path"` (upstream `Hash` arm): only `include` is a
/// supported directive; anything else is a parse error.
pub(crate) fn include_stmt<'a>() -> BP<'a, Statement> {
    tok(TokenKind::Hash)
        .then(ident_tok().try_map(|t, span| {
            if t.raw == "include" {
                Ok(t)
            } else {
                Err(Rich::custom(
                    span,
                    format!("expected include directive, found `{}`", t.raw),
                ))
            }
        }))
        .then(include_string())
        .map(|((hash_tok, _dir), path)| {
            Statement::new(
                Span::encompassing(hash_tok.span, path.span),
                StatementKind::Include(path.value),
            )
        })
        .boxed()
}

/// `{ statements }` block (upstream `OpenBrace` arm).
pub(crate) fn block_stmt(stmt: BP<'_, Statement>) -> BP<'_, Statement> {
    tok(TokenKind::OpenBrace)
        .then(stmt_list(stmt, true))
        .then(tok(TokenKind::CloseBrace))
        .map(|((open, statements), close)| {
            Statement::new(
                Span::encompassing(open.span, close.span),
                StatementKind::Block(statements),
            )
        })
        .boxed()
}

/// `@PCode { … }` inline pcode statement (upstream `PCode` arm).
/// Codegen rejects inline pcode loudly (internal Action IR only,
///  decision); the AST node is kept for parity.
pub(crate) fn pcode_stmt<'a>() -> BP<'a, Statement> {
    tok(TokenKind::PCode)
        .map(|t| {
            Statement::new(
                t.span,
                StatementKind::InlinePCode(super::pcode_lines::parse_pcode_lines(t.raw)),
            )
        })
        .boxed()
}

/// `do stmt while (expr);` (addition).
pub(crate) fn do_stmt<'a>(expr: BP<'a, Expr>, stmt: BP<'a, Statement>) -> BP<'a, Statement> {
    ident_is("do")
        .then(stmt)
        .then(kw(Keyword::While))
        .then_ignore(tok(TokenKind::OpenParen))
        .then(expr)
        .then(tok(TokenKind::CloseParen))
        .map(|((((do_tok, body), _while_tok), condition), close)| {
            Statement::new(
                Span::encompassing(do_tok.span, close.span),
                StatementKind::DoWhile {
                    condition,
                    body: Box::new(body),
                },
            )
        })
        .boxed()
}

/// Timeline handler keyword (`on` / `onClipEvent`), returning
/// `(token, is_clip_event)`.
fn handler_kw<'a>() -> BP<'a, (Token<'a>, bool)> {
    skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(|t: Token<'a>, span| {
                if t.kind == TokenKind::Identifier && t.raw == "onClipEvent" {
                    Ok((t, true))
                } else if t.kind == TokenKind::Identifier && t.raw == "on" {
                    Ok((t, false))
                } else {
                    Err(Rich::custom(span, "expected timeline handler"))
                }
            }),
        )
        .boxed()
}

/// `on(event) stmt` / `onClipEvent(event) stmt` (
/// addition): the event must be a bare identifier; resolution
/// lowers the handler to a `this.on<Event>` assignment (or
/// rejects unknown events loudly — see resolver).
pub(crate) fn timeline_stmt<'a>(expr: BP<'a, Expr>, stmt: BP<'a, Statement>) -> BP<'a, Statement> {
    handler_kw()
        .then_ignore(tok(TokenKind::OpenParen))
        .then(expr)
        .then_ignore(tok(TokenKind::CloseParen))
        .then(stmt)
        .try_map(|(((kw_tok, clip_event), event_expr), body), span| {
            let event = match &event_expr.value {
                crate::ast::ExprKind::Constant(crate::ast::ConstantKind::Identifier(name)) => {
                    Spanned::new(event_expr.span, name.clone())
                }
                _ => {
                    return Err(Rich::custom(
                        span,
                        "timeline handler event must be a bare identifier",
                    ));
                }
            };
            Ok(Statement::new(
                Span::encompassing(kw_tok.span, body.span),
                StatementKind::TimelineHandler {
                    clip_event,
                    event,
                    body: Box::new(body),
                },
            ))
        })
        .boxed()
}

/// `class …` (upstream `Class` arm).
pub(crate) fn class_stmt<'a>(expr: BP<'a, Expr>, stmt: BP<'a, Statement>) -> BP<'a, Statement> {
    kw(Keyword::Class)
        .then(class_definition(stmt, expr))
        .map(|(kw_tok, pieces)| class_statement(kw_tok.span, false, pieces))
        .boxed()
}

/// `dynamic class …` (upstream `Dynamic` arm: keyword consumed,
/// class parsed normally).
pub(crate) fn dynamic_class_stmt<'a>(
    expr: BP<'a, Expr>,
    stmt: BP<'a, Statement>,
) -> BP<'a, Statement> {
    kw(Keyword::Dynamic)
        .then_ignore(kw(Keyword::Class))
        .then(class_definition(stmt, expr))
        .map(|(dyn_tok, pieces)| class_statement(dyn_tok.span, false, pieces))
        .boxed()
}

/// `intrinsic class …` (addition).
pub(crate) fn intrinsic_stmt<'a>(expr: BP<'a, Expr>, stmt: BP<'a, Statement>) -> BP<'a, Statement> {
    ident_is("intrinsic")
        .then_ignore(kw(Keyword::Class))
        .then(class_definition(stmt, expr))
        .map(|(intr_tok, pieces)| class_statement(intr_tok.span, true, pieces))
        .boxed()
}

/// `interface …` (upstream `Interface` arm).
pub(crate) fn interface_stmt<'a>() -> BP<'a, Statement> {
    kw(Keyword::Interface)
        .then(interface_definition())
        .map(|(kw_tok, (name, extends, body, inner_span))| {
            Statement::new(
                Span::encompassing(kw_tok.span, inner_span),
                StatementKind::Interface {
                    name,
                    extends,
                    body,
                },
            )
        })
        .boxed()
}

/// Expression statement (upstream fallback arm).
pub(crate) fn expr_stmt(expr: BP<'_, Expr>) -> BP<'_, Statement> {
    expr.map(|e| Statement::new(e.span, StatementKind::Expr(e)))
        .boxed()
}

/// Guard: fail (without consuming) when the statement starts
/// with a timeline-handler head (`on`/`onClipEvent` followed by
/// `(`). `timeline_stmt` is tried earlier in the dispatch; if it
/// failed (e.g. non-identifier event), the expression fallback
/// must not silently reparse the handler as call+block (the
/// upstream miscompile this port fixes) — the guard makes the
/// statement fail so recovery reports a diagnostic instead.
fn not_timeline_start<'a>() -> BP<'a, ()> {
    custom::<_, &[Token<'a>], (), crate::parser::Extra<'a>>(|inp| {
        let checkpoint = inp.save();
        while matches!(inp.peek_ref().map(|t| t.kind), Some(TokenKind::Newline)) {
            let _ = inp.next_ref();
        }
        let is_handler = matches!(
            inp.peek_ref(),
            Some(t) if t.kind == TokenKind::Identifier && (t.raw == "on" || t.raw == "onClipEvent")
        );
        let mut bad = false;
        if is_handler {
            let _ = inp.next_ref();
            while matches!(inp.peek_ref().map(|t| t.kind), Some(TokenKind::Newline)) {
                let _ = inp.next_ref();
            }
            bad = matches!(inp.peek_ref().map(|t| t.kind), Some(TokenKind::OpenParen));
        }
        inp.rewind(checkpoint);
        if bad {
            let cursor = inp.cursor();
            Err(Rich::custom(
                inp.span_since(&cursor),
                "invalid timeline handler: expected a bare identifier event",
            ))
        } else {
            Ok(())
        }
    })
    .boxed()
}

/// Expression statement with the timeline-handler guard.
pub(crate) fn guarded_expr_stmt(expr: BP<'_, Expr>) -> BP<'_, Statement> {
    not_timeline_start().ignore_then(expr_stmt(expr)).boxed()
}
