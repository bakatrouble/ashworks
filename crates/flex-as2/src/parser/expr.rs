//! Expression grammar (upstream precedence-rotation algorithm).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/expression.rs` and
//! `.../parser/operator.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): winnow combinators
//! translated to chumsky. Upstream's imperative `expr_next` loop
//! (which threads a runtime `prior` expression) becomes a parsed
//! step list folded left-to-right (`fold_steps`); the rotation
//! functions in `operator.rs` are unchanged, so trees — including
//! the `op_precedence` sample shapes — match upstream exactly.
//! One behavioral consequence of step pre-parsing: a postfix
//! `++`/`--` after a non-constant primary is a parse error from
//! the fold (upstream errors from its `binary_operator` table);
//! the diagnostic class and span match.

use super::decl::function_parser;
use super::operator::{expr_for_unary_operator, rewrite_leftmost_expr};
use super::steps::with_steps;
use super::{BP, comma_sep, ident_tok, kw, skip_nl, tok};
use crate::ast::{Affix, ConstantKind, Expr, ExprKind, Statement, UnaryOperator};
use crate::span::{Span, Spanned};
use crate::tokens::{Keyword, Operator, Token, TokenKind};
use chumsky::prelude::*;
use std::borrow::Cow;

/// The recursive expression parser (asc-parser `expr_parser`
/// shape): the body closes over its own handle plus a statement
/// parser for function-literal bodies.
pub(crate) fn expr_parser<'a>() -> BP<'a, Expr<'a>> {
    recursive::<'a, 'a, &'a [Token<'a>], Expr<'a>, crate::parser::Extra<'_>, _, _>(|expr| {
        let expr_b: BP<'a, Expr<'a>> = expr.boxed();
        let stmt_b = super::stmt::stmt_parser(expr_b.clone());
        expr_body(expr_b, stmt_b).boxed()
    })
    .boxed()
}

/// `expr_list`: zero or more comma-separated expressions (upstream
/// `separated(0.., expression, Comma)`; a trailing comma is an
/// error upstream and here — the separator is rewound and the
/// caller's closing-token match reports it).
pub(crate) fn expr_list<'a>(expr: BP<'a, Expr<'a>>) -> BP<'a, Vec<Expr<'a>>> {
    separated0(expr, comma_sep())
}

/// Comma-separated list, zero or more items.
pub(crate) fn separated0<'a, O: Clone + Send + Sync + 'a>(
    item: BP<'a, O>,
    sep: BP<'a, ()>,
) -> BP<'a, Vec<O>> {
    item.clone()
        .then(sep.ignore_then(item.clone()).repeated().collect::<Vec<_>>())
        .map(|(first, rest)| {
            let mut v = vec![first];
            v.extend(rest);
            v
        })
        .or_not()
        .map(Option::unwrap_or_default)
        .boxed()
}

/// Comma-separated list, one or more items.
pub(crate) fn separated1<'a, O: Clone + Send + Sync + 'a>(
    item: BP<'a, O>,
    sep: BP<'a, ()>,
) -> BP<'a, Vec<O>> {
    item.clone()
        .then(sep.ignore_then(item.clone()).repeated().collect::<Vec<_>>())
        .map(|(first, rest)| {
            let mut v = vec![first];
            v.extend(rest);
            v
        })
        .boxed()
}

/// String literal unescaping (upstream `parser::string`): only
/// `\n \r \t \\ \" \'` are escapes; any other escaped char keeps
/// both characters.
pub(crate) fn unescape_string(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut iter = raw.chars();
    while let Some(ch) = iter.next() {
        if ch == '\\' {
            match iter.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') | None => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
            }
        } else {
            out.push(ch);
        }
    }
    Cow::Owned(out)
}

/// Constant token → `ConstantKind` (upstream `constant`/`integer`/
/// `float`): integers try `i32` (hex-aware) then `f64`.
fn constant_of(tok: Token<'_>, span: SimpleSpan) -> Result<ConstantKind<'_>, Rich<'_, Token<'_>>> {
    match tok.kind {
        TokenKind::String(_) => Ok(ConstantKind::String(unescape_string(tok.raw))),
        TokenKind::Identifier => Ok(ConstantKind::Identifier(tok.raw)),
        TokenKind::Float => float_of(tok.raw)
            .map(ConstantKind::Float)
            .ok_or_else(|| Rich::custom(span, format!("invalid float `{}`", tok.raw))),
        TokenKind::Integer => {
            if let Some(v) = integer_of(tok.raw) {
                Ok(ConstantKind::Integer(v))
            } else if let Some(v) = float_of(tok.raw) {
                Ok(ConstantKind::Float(v))
            } else {
                Err(Rich::custom(span, format!("invalid integer `{}`", tok.raw)))
            }
        }
        _ => Err(Rich::custom(span, "expected constant")),
    }
}

fn float_of(raw: &str) -> Option<f64> {
    if let Some(hex) = raw.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok().map(f64::from)
    } else {
        raw.parse::<f64>().ok()
    }
}

fn integer_of(raw: &str) -> Option<i32> {
    if let Some(hex) = raw.strip_prefix("0x") {
        i32::from_str_radix(hex, 16).ok()
    } else {
        raw.parse::<i32>().ok()
    }
}

fn prefix_parser<'a>(expr: BP<'a, Expr<'a>>) -> BP<'a, Expr<'a>> {
    // Prefix unary operators (upstream arms 1-6): parse a full
    // recursive expression and push the unary onto its leftmost
    // leaf via the rotation; no suffix steps after.
    let prefix_op = |op_tok: TokenKind, make: fn() -> UnaryOperator| {
        tok(op_tok)
            .then(expr.clone())
            .map(move |(t, e)| expr_for_unary_operator(make(), Box::new(e), t.span))
            .boxed()
    };
    let prefix_sub = prefix_op(TokenKind::Operator(Operator::Sub), || UnaryOperator::Sub);
    let prefix_add = prefix_op(TokenKind::Operator(Operator::Add), || UnaryOperator::Add);
    let prefix_inc = prefix_op(TokenKind::Operator(Operator::Increment), || {
        UnaryOperator::Increment(Affix::Prefix)
    });
    let prefix_dec = prefix_op(TokenKind::Operator(Operator::Decrement), || {
        UnaryOperator::Decrement(Affix::Prefix)
    });
    let prefix_bitnot = prefix_op(TokenKind::Operator(Operator::BitNot), || {
        UnaryOperator::BitNot
    });
    let prefix_not = tok(TokenKind::Operator(Operator::LogicalNot))
        .or(kw(Keyword::Not))
        .then(expr.clone())
        .map(|(t, e)| expr_for_unary_operator(UnaryOperator::LogicalNot, Box::new(e), t.span))
        .boxed();

    prefix_sub
        .or(prefix_add)
        .or(prefix_inc)
        .or(prefix_dec)
        .or(prefix_bitnot)
        .or(prefix_not)
        .boxed()
}

fn primary_parser<'a>(expr: BP<'a, Expr<'a>>) -> BP<'a, Expr<'a>> {
    // `( expr )` → Parenthesis, then suffixes.
    let paren = tok(TokenKind::OpenParen)
        .then(expr.clone())
        .then(tok(TokenKind::CloseParen))
        .map(|((open, val), close)| {
            Expr::new(
                Span::encompassing(open.span, close.span),
                ExprKind::Parenthesis(Box::new(val)),
            )
        })
        .boxed();
    let paren = with_steps(paren, expr.clone());

    // `new expr` → Call becomes New{args}; anything else becomes
    // New{args: []}; then suffixes.
    let new_expr = kw(Keyword::New)
        .then(expr.clone())
        .map(|(kw_tok, val)| {
            let val_span = val.span;
            match val.value {
                ExprKind::Call { name, args } => Expr::new(
                    Span::encompassing(kw_tok.span, args.last().map_or(kw_tok.span, |e| e.span)),
                    ExprKind::New { name, args },
                ),
                other => Expr::new(
                    Span::encompassing(kw_tok.span, val_span),
                    ExprKind::New {
                        name: Box::new(Expr::new(val_span, other)),
                        args: vec![],
                    },
                ),
            }
        })
        .boxed();
    let new_expr = with_steps(new_expr, expr.clone());

    // `typeof`/`delete`/`void`: rewrite the leftmost leaf, then
    // suffixes.
    let wrap_leftmost = |keyword: Keyword, wrap: fn(Box<Expr<'a>>) -> ExprKind<'a>| {
        kw(keyword)
            .then(expr.clone())
            .map(move |(kw_tok, mut value)| {
                let start = kw_tok.span;
                rewrite_leftmost_expr(&mut value, |e| {
                    let span = Span::encompassing(start, e.span);
                    Expr::new(span, wrap(Box::new(e)))
                });
                value
            })
            .boxed()
    };
    let typeof_expr = with_steps(
        wrap_leftmost(Keyword::TypeOf, ExprKind::TypeOf),
        expr.clone(),
    );
    let delete_expr = with_steps(
        wrap_leftmost(Keyword::Delete, ExprKind::Delete),
        expr.clone(),
    );
    let void_expr = with_steps(wrap_leftmost(Keyword::Void, ExprKind::Void), expr.clone());

    paren
        .or(new_expr)
        .or(typeof_expr)
        .or(delete_expr)
        .or(void_expr)
        .boxed()
}

/// The expression body (upstream `expression` dispatch). Each
/// alternative mirrors one upstream arm, spans included.
fn expr_body<'a>(expr: BP<'a, Expr<'a>>, stmt_b: BP<'a, Statement<'a>>) -> BP<'a, Expr<'a>> {
    // Constants, then suffixes.
    let constant_tok = skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(|t: Token<'a>, span| {
                if matches!(
                    t.kind,
                    TokenKind::String(_)
                        | TokenKind::Identifier
                        | TokenKind::Float
                        | TokenKind::Integer
                ) {
                    Ok(t)
                } else {
                    Err(Rich::custom(span, "expected constant"))
                }
            }),
        )
        .boxed();
    let constant = constant_tok
        .try_map(|t, span| {
            let span_of_tok = t.span;
            constant_of(t, span).map(|value| Expr::new(span_of_tok, ExprKind::Constant(value)))
        })
        .boxed();
    let constant = with_steps(constant, expr.clone());

    // Object literal.
    let object_def = separated0(
        ident_tok()
            .then_ignore(tok(TokenKind::Colon))
            .then(expr.clone())
            .map(|(name, value)| (name.raw, value))
            .boxed(),
        comma_sep(),
    );
    let object = tok(TokenKind::OpenBrace)
        .then(object_def)
        .then(tok(TokenKind::CloseBrace))
        .map(|((open, def), close)| {
            Expr::new(
                Span::encompassing(open.span, close.span),
                ExprKind::InitObject(def),
            )
        })
        .boxed();
    let object = with_steps(object, expr.clone());

    // Array literal.
    let array = tok(TokenKind::OpenBracket)
        .then(expr_list(expr.clone()))
        .then(tok(TokenKind::CloseBracket))
        .map(|((open, def), close)| {
            Expr::new(
                Span::encompassing(open.span, close.span),
                ExprKind::InitArray(def),
            )
        })
        .boxed();
    let array = with_steps(array, expr.clone());

    // Function literal.
    let func: BP<'a, Expr<'a>> = function_parser(stmt_b)
        .map(|f| Expr::new(f.span, ExprKind::Function(f.value)))
        .boxed();
    let func = with_steps(func, expr.clone());

    // Legacy get(x)/set(x, v).
    let get_var = kw(Keyword::Get)
        .then(
            tok(TokenKind::OpenParen)
                .ignore_then(expr.clone())
                .then(tok(TokenKind::CloseParen)),
        )
        .map(|(kw_tok, (name, close))| {
            Expr::new(
                Span::encompassing(kw_tok.span, close.span),
                ExprKind::GetVariable(Box::new(name)),
            )
        })
        .boxed();
    let get_var = with_steps(get_var, expr.clone());
    let set_var = kw(Keyword::Set)
        .then(
            tok(TokenKind::OpenParen)
                .ignore_then(expr.clone())
                .then_ignore(tok(TokenKind::Comma))
                .then(expr.clone())
                .then(tok(TokenKind::CloseParen)),
        )
        .map(|(kw_tok, ((name, value), close))| {
            Expr::new(
                Span::encompassing(kw_tok.span, close.span),
                ExprKind::SetVariable(Box::new(name), Box::new(value)),
            )
        })
        .boxed();
    let set_var = with_steps(set_var, expr.clone());

    prefix_parser(expr.clone())
        .or(primary_parser(expr.clone()))
        .or(constant)
        .or(object)
        .or(array)
        .or(func)
        .or(get_var)
        .or(set_var)
        .boxed()
}

/// Re-export for `decl` (function signature types share the
/// expression-level type-name parser, upstream `type_name`).
pub(crate) fn type_name<'a>() -> BP<'a, Spanned<&'a str>> {
    tok(TokenKind::Colon)
        .ignore_then(
            ident_tok()
                .map(|t| Spanned::new(t.span, t.raw))
                .or(kw(Keyword::Void).map(|t| Spanned::new(t.span, "Void"))),
        )
        .boxed()
}
