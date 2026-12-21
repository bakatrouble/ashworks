//! Expression suffix steps (`expr_next` arms) as data: parsed by
//! `step_parser`, folded left-to-right over the primary by
//! `fold_steps` (upstream `expr_next` recursion with the
//! precedence rotation from `operator.rs`).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/expression.rs`
//! `expr_next`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: the imperative loop
//! threading a runtime `prior` becomes a step list folded in
//! `try_map`; span constructions are upstream's.

use super::expr::expr_list;
use super::operator::expr_for_binary_operator;
use super::{BP, any_operator, ident_tok, skip_nl, tok};
use crate::ast::{Affix, BinaryOperator, ConstantKind, Expr, ExprKind, UnaryOperator};
use crate::span::{Span, Spanned};
use crate::tokens::{Operator, Token, TokenKind};
use chumsky::prelude::*;

/// One suffix step after a primary (upstream `expr_next` arms), as
/// data: parsed by `step_parser`, folded by `fold_steps`.
enum Step<'a> {
    Call {
        args: Vec<Expr>,
        close_span: Span,
    },
    Postfix {
        op: UnaryOperator,
        span: Span,
    },
    Binary {
        op: BinaryOperator,
        rhs: Expr,
    },
    KeywordBinary {
        op: BinaryOperator,
        rhs: Expr,
    },
    FieldDot {
        name: Spanned<&'a str>,
        dot_span: Span,
    },
    NullCondField {
        name: Spanned<&'a str>,
        dot_span: Span,
    },
    Descendants {
        name: Spanned<&'a str>,
        dot_span: Span,
    },
    Filter {
        predicate: Expr,
    },
    ApplyType {
        params: Vec<Expr>,
    },
    Index {
        name: Expr,
        open_span: Span,
        close_span: Span,
    },
    Ternary {
        yes: Expr,
        no: Expr,
    },
}

/// Upstream `ExprKind::can_postfix`: postfix `++`/`--` only after
/// a constant primary.
fn can_postfix(kind: &ExprKind) -> bool {
    matches!(kind, ExprKind::Constant(_))
}

/// Fold parsed steps over `prior`, mirroring upstream `expr_next`
/// recursion (binary/keyword-binary steps are terminal: upstream
/// returns after rotating; anything parsed after them belongs to
/// the already-consumed right-hand expression, so trailing steps
/// here are an internal inconsistency — surfaced loudly).
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive suffix-step fold kept in one match"
)]
fn fold_steps(
    mut prior: Expr,
    steps: Vec<Step<'_>>,
    span: SimpleSpan,
) -> Result<Expr, Rich<'_, Token<'_>, SimpleSpan>> {
    let mut steps = steps.into_iter();
    loop {
        let Some(step) = steps.next() else {
            return Ok(prior);
        };
        match step {
            Step::Call { args, close_span } => {
                prior = Expr::new(
                    Span::encompassing(prior.span, close_span),
                    ExprKind::Call {
                        name: Box::new(prior),
                        args,
                    },
                );
            }
            Step::Postfix { op, span: op_span } => {
                if !can_postfix(&prior.value) {
                    return Err(Rich::custom(
                        span,
                        "unexpected postfix operator after non-constant expression",
                    ));
                }
                prior = Expr::new(op_span, ExprKind::UnaryOperator(op, Box::new(prior)));
            }
            Step::FieldDot { name, dot_span } => {
                prior = Expr::new(
                    Span::encompassing(dot_span, name.span),
                    ExprKind::Field(
                        Box::new(prior),
                        Box::new(Expr::new(
                            name.span,
                            ExprKind::Constant(ConstantKind::String(name.value.to_owned())),
                        )),
                    ),
                );
            }
            Step::NullCondField { name, dot_span } => {
                prior = Expr::new(
                    Span::encompassing(dot_span, name.span),
                    ExprKind::NullConditional {
                        base: Box::new(prior),
                        name: Box::new(Expr::new(
                            name.span,
                            ExprKind::Constant(ConstantKind::String(name.value.to_owned())),
                        )),
                    },
                );
            }
            Step::Descendants { name, dot_span } => {
                prior = Expr::new(
                    Span::encompassing(dot_span, name.span),
                    ExprKind::Descendants {
                        object: Box::new(prior),
                        name: Box::new(Expr::new(
                            name.span,
                            ExprKind::Constant(ConstantKind::String(name.value.to_owned())),
                        )),
                    },
                );
            }
            Step::Filter { predicate } => {
                let span = Span::encompassing(prior.span, predicate.span);
                prior = Expr::new(
                    span,
                    ExprKind::Filter {
                        object: Box::new(prior),
                        predicate: Box::new(predicate),
                    },
                );
            }
            Step::ApplyType { params } => {
                let span = params.last().map_or(prior.span, |p| p.span);
                let span = Span::encompassing(prior.span, span);
                prior = Expr::new(
                    span,
                    ExprKind::ApplyType {
                        object: Box::new(prior),
                        params,
                    },
                );
            }
            Step::Index {
                name,
                open_span,
                close_span,
            } => {
                prior = Expr::new(
                    Span::encompassing(open_span, close_span),
                    ExprKind::Field(Box::new(prior), Box::new(name)),
                );
            }
            Step::Ternary { yes, no } => {
                prior = Expr::new(
                    Span::encompassing(prior.span, no.span),
                    ExprKind::Ternary {
                        condition: Box::new(prior),
                        yes: Box::new(yes),
                        no: Box::new(no),
                    },
                );
            }
            Step::Binary { op, rhs } | Step::KeywordBinary { op, rhs } => {
                if steps.next().is_some() {
                    // Unreachable for a full recursive RHS (see
                    // module docs); never drop tokens silently.
                    return Err(Rich::custom(
                        span,
                        "internal parser error: trailing expression steps",
                    ));
                }
                return Ok(expr_for_binary_operator(op, Box::new(prior), Box::new(rhs)));
            }
        }
    }
}

/// One suffix step (upstream `expr_next` arms, minus the
/// binary-operator arm's failure case which becomes step failure
/// and stops the repetition — the enclosing context reports).
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive suffix-step parser table kept in one place"
)]
fn step_parser<'a>(expr: BP<'a, Expr>) -> BP<'a, Step<'a>> {
    let call = tok(TokenKind::OpenParen)
        .ignore_then(expr_list(expr.clone()))
        .then(tok(TokenKind::CloseParen))
        .map(|(args, close)| Step::Call {
            args,
            close_span: close.span,
        })
        .boxed();
    let postfix_inc = tok(TokenKind::Operator(Operator::Increment))
        .map(|t| Step::Postfix {
            op: UnaryOperator::Increment(Affix::Postfix),
            span: t.span,
        })
        .boxed();
    let postfix_dec = tok(TokenKind::Operator(Operator::Decrement))
        .map(|t| Step::Postfix {
            op: UnaryOperator::Decrement(Affix::Postfix),
            span: t.span,
        })
        .boxed();
    let binary = any_operator()
        .try_map(|t: Token<'a>, span| match t.kind {
            TokenKind::Operator(op) => super::operator::from_operator_token(op).ok_or_else(|| {
                Rich::custom(
                    span,
                    format!("expected binary operator, found {}", op.text()),
                )
            }),
            _ => Err(Rich::custom(span, "expected binary operator")),
        })
        .then(expr.clone())
        .map(|(op, rhs)| Step::Binary { op, rhs })
        .boxed();
    let keyword_binary = skip_nl()
        .ignore_then(
            any::<'_, _, crate::parser::Extra<'_>>().try_map(|t: Token<'a>, span| {
                if let TokenKind::Keyword(k) = t.kind
                    && let Some(op) = super::operator::binary_operator_for_keyword(k)
                {
                    return Ok(op);
                }
                // Contextual keyword operators (decompiler-emitted
                // spellings): `as`/`is` stay plain identifiers
                // elsewhere, so variable/member uses keep working.
                if t.kind == TokenKind::Identifier {
                    match t.raw {
                        "as" => return Ok(BinaryOperator::As),
                        "is" => return Ok(BinaryOperator::Is),
                        _ => {}
                    }
                }
                Err(Rich::custom(span, "expected keyword operator"))
            }),
        )
        .then(expr.clone())
        .map(|(op, rhs)| Step::KeywordBinary { op, rhs })
        .boxed();
    let field_dot = tok(TokenKind::Period)
        .then(ident_tok())
        .map(|(dot, name)| Step::FieldDot {
            name: Spanned::new(name.span, name.raw),
            dot_span: dot.span,
        })
        .boxed();
    let null_cond_field = tok(TokenKind::Question)
        .ignore_then(tok(TokenKind::Period))
        .then(ident_tok())
        .map(|(dot, name)| Step::NullCondField {
            name: Spanned::new(name.span, name.raw),
            dot_span: dot.span,
        })
        .boxed();
    let descendants = tok(TokenKind::Period)
        .ignore_then(tok(TokenKind::Period))
        .then(ident_tok())
        .map(|(_second, name)| Step::Descendants {
            name: Spanned::new(name.span, name.raw),
            dot_span: name.span,
        })
        .boxed();
    let filter = tok(TokenKind::Period)
        .ignore_then(tok(TokenKind::OpenParen))
        .ignore_then(expr.clone())
        .then(tok(TokenKind::CloseParen))
        .map(|(predicate, _close)| Step::Filter { predicate })
        .boxed();
    let star_param = tok(TokenKind::Operator(Operator::Multiply))
        .map(|t| {
            Expr::new(
                t.span,
                ExprKind::Constant(ConstantKind::Identifier("*".to_string())),
            )
        })
        .boxed();
    let apply_type = tok(TokenKind::Period)
        .ignore_then(tok(TokenKind::Operator(Operator::LessThan)))
        .ignore_then(expr_list(star_param.or(expr.clone()).boxed()))
        .then(tok(TokenKind::Operator(Operator::GreaterThan)))
        .map(|(params, _close)| Step::ApplyType { params })
        .boxed();
    let ternary = tok(TokenKind::Question)
        .ignore_then(expr.clone())
        .then(tok(TokenKind::Colon))
        .then(expr.clone())
        .map(|((yes, _colon), no)| Step::Ternary { yes, no })
        .boxed();
    let index = tok(TokenKind::OpenBracket)
        .then(expr.clone())
        .then(tok(TokenKind::CloseBracket))
        .map(|((open, name), close)| Step::Index {
            name,
            open_span: open.span,
            close_span: close.span,
        })
        .boxed();
    call.or(postfix_inc)
        .or(postfix_dec)
        .or(binary)
        .or(keyword_binary)
        .or(descendants)
        .or(filter)
        .or(apply_type)
        .or(null_cond_field)
        .or(field_dot)
        .or(ternary)
        .or(index)
        .boxed()
}

/// Parse suffix steps and fold them over `primary` (upstream
/// `expr_next(primary)` tail): `primary.then(steps)` + try-fold.
pub(crate) fn with_steps<'a>(primary: BP<'a, Expr>, expr: BP<'a, Expr>) -> BP<'a, Expr> {
    primary
        .then(step_parser(expr).repeated().collect::<Vec<_>>())
        .try_map(|(prior, steps), span| fold_steps(prior, steps, span))
        .boxed()
}
