//! Spike postfix-step grammar (mirrors `parseFullPostfixExpressionPrime`
//! and the `new`-operand prime): member/descendant/qualified/
//! computed/call steps folded over an atom.

use super::error::SpikeError;
use super::primary::{at_qualified_tail, member_text, qualified_tail};
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, expect_insert, is_member_name, kind_is,
    member_name, peek_kind, peek_map, peek_span, thru, tok_at, token_if,
};
use super::types::type_args;
use crate::ast::{Expr, ExprKind, Qualified, Selector, SelectorKind, UnOp};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

/// Argument list contents (after `(`): comma-separated expressions,
/// trailing comma tolerated (mirrors `Parser::parse_args`).
pub(crate) fn args_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Vec<Expr>> {
    // EOF-only operand recovery: production `parse_args` loops
    // while not at `)` (EOF included), so a missing argument at
    // EOF reports the operand error before the `)` error; at a
    // real `)` the element must fail cleanly (empty arg list).
    let eof_operand = super::recover_spike::eof_missing_operand(ctx);
    let elem = custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        if peek_map(inp, |_| ()).is_none() {
            inp.parse(eof_operand.clone())
        } else {
            inp.parse(self_expr.clone())
        }
    });
    elem.separated_by(kind_is(&TokenKind::Comma))
        .allow_trailing()
        .collect::<Vec<_>>()
        .boxed()
}

/// Array/vector element: an expression or an elision (`,,` → `null`
/// without consuming the comma; the separator consumes it).
pub(crate) fn element_parser<'a>(_ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        let is_elision = peek_map(inp, |t| matches!(t.kind, TokenKind::Comma)).unwrap_or(false);
        if is_elision {
            let ctx = super::tokens::state_ctx(inp.state()).clone();
            let span = thru(&ctx, peek_span(inp), cursor_index(inp));
            Ok(Expr::new(ExprKind::Null, span))
        } else {
            inp.parse(self_expr.clone())
        }
    })
    .boxed()
}

/// Recover a missing primary by skipping to an identifier and continuing
/// the expression, as the handwritten parser's identifier recovery does.
pub(crate) fn recover_to_ident(expr: BP<'_, Expr>) -> BP<'_, Expr> {
    custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        inp.state().recovered_error = true;
        while peek_map(inp, |t| {
            !matches!(
                t.kind,
                TokenKind::Ident(_) | TokenKind::Semi | TokenKind::LBrace | TokenKind::RBrace
            )
        })
        .unwrap_or(false)
        {
            super::tokens::take_next(inp);
        }
        if peek_map(inp, |t| matches!(t.kind, TokenKind::Ident(_))).unwrap_or(false) {
            inp.parse(expr.clone())
        } else {
            let span = peek_span(inp);
            Ok(Expr::new(ExprKind::Ident(String::new()), span))
        }
    })
    .boxed()
}

/// One postfix step outcome (the base expression is the fold input).
pub(crate) enum PostStep {
    Member(SelectorKind, crate::lexer::Span),
    QualifiedStep(Qualified),
    Call(Vec<Expr>),
    IncDec(UnOp),
}

pub(crate) fn apply_steps<'a>(
    _ctx: &Ctx,
    atom: BP<'a, Expr>,
    step_parser: BP<'a, PostStep>,
    full: bool,
) -> BP<'a, Expr> {
    custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
        let ctx = super::tokens::state_ctx(inp.state()).clone();
        let mut lhs = inp.parse(atom.clone())?;
        for step_count in 0..=crate::parser::chumsky::tokens::MAX_CHAIN_STEPS {
            if step_count == crate::parser::chumsky::tokens::MAX_CHAIN_STEPS {
                return Err(super::tokens::chain_depth_error(inp));
            }
            let starter = peek_map(inp, |t| match t.kind {
                TokenKind::Dot
                | TokenKind::DotDot
                | TokenKind::ColonColon
                | TokenKind::LBracket => true,
                TokenKind::LParen if full => true,
                TokenKind::PlusPlus | TokenKind::MinusMinus if full && !t.newline_before => true,
                _ => false,
            })
            .unwrap_or(false);
            if !starter {
                break;
            }
            // `ns::name` define splicing in a config namespace
            // (mirrors the hand parser's `postfix_step` ColonColon
            // arm): a folded define replaces the qualified name,
            // and an undefined name records
            // `Access of undefined property {name}.` at the name
            // in parser state (an `Err` here would be rewound away by
            // committed-position `.or_not()` recovery) and keeps
            // the qualified form.
            let config_ns_name = match &lhs.kind {
                ExprKind::Ident(ns) if super::config_stmt::is_config_ns(inp.state(), ns) => {
                    Some(ns.clone())
                }
                _ => None,
            };
            if let Some(ns) = config_ns_name
                && inp.state().pending.is_empty()
                && peek_map(inp, |t| matches!(t.kind, TokenKind::ColonColon)).unwrap_or(false)
            {
                let idx = cursor_index(inp);
                if let TokenKind::Ident(name) = &tok_at(&ctx, idx + 1).kind {
                    let name = name.clone();
                    let splice = inp
                        .state()
                        .defines
                        .splices
                        .get(&(ns, name.clone()))
                        .cloned();
                    match splice {
                        Some(splice) => {
                            super::tokens::take_next(inp);
                            super::tokens::take_next(inp);
                            let end = cursor_index(inp);
                            lhs = splice.at(thru(&ctx, lhs.span, end));
                            continue;
                        }
                        None => {
                            inp.state().config_errors.push(SpikeError::at(
                                SimpleSpan::from(idx + 1..idx + 1),
                                format!("Access of undefined property {name}."),
                            ));
                        }
                    }
                }
            }
            let before = inp.cursor();
            let step = match inp.parse(step_parser.clone()) {
                Ok(step) => step,
                Err(err) => return Err(err),
            };
            let end = inp.span_since(&before).end;
            let start = lhs.span;
            lhs = match step {
                PostStep::Member(kind, dot) => {
                    let selector = Selector {
                        kind,
                        span: thru(&ctx, dot, end),
                    };
                    Expr::new(
                        ExprKind::Member {
                            base: Box::new(lhs),
                            selector,
                        },
                        thru(&ctx, start, end),
                    )
                }
                PostStep::QualifiedStep(mut qualified) => {
                    qualified.qualifier = Some(Box::new(lhs));
                    Expr::new(ExprKind::Qualified(qualified), thru(&ctx, start, end))
                }
                PostStep::Call(args) => Expr::new(
                    ExprKind::Call {
                        callee: Box::new(lhs),
                        args,
                    },
                    thru(&ctx, start, end),
                ),
                PostStep::IncDec(op) => Expr::new(
                    ExprKind::Unary {
                        op,
                        operand: Box::new(lhs),
                    },
                    thru(&ctx, start, end),
                ),
            };
        }
        Ok(lhs)
    })
    .boxed()
}

/// Selector-kind parser after `.` (mirrors `postfix_dot`).
fn dot_selector<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, SelectorKind> {
    let filter = kind_is(&TokenKind::LParen)
        .ignore_then(
            self_expr
                .clone()
                .separated_by(kind_is(&TokenKind::Comma))
                .allow_trailing()
                .collect::<Vec<_>>(),
        )
        .then_ignore(expect_insert(ctx, TokenKind::RParen))
        .map(SelectorKind::Filter);
    let apply = kind_is(&TokenKind::Lt)
        .ignore_then(type_args(ctx))
        .map(SelectorKind::ApplyType);
    let at_form = kind_is(&TokenKind::At)
        .ignore_then(at_qualified_tail(ctx, self_expr.clone()))
        .map(SelectorKind::Qualified);
    let ns_name = token_if("identifier", is_member_name).map_with({
        move |tok, extra| {
            let end = extra.span().end;
            let ctx = super::tokens::state_ctx(extra.state());
            Expr::new(ExprKind::Ident(member_text(&tok)), thru(ctx, tok.span, end))
        }
    });
    let ns_form = ns_name
        .then_ignore(peek_kind(&TokenKind::ColonColon))
        .then_ignore(kind_is(&TokenKind::ColonColon))
        .then(qualified_tail(ctx, self_expr.clone(), false))
        .map(|(qualifier, tail)| {
            let mut tail = tail;
            tail.qualifier = Some(Box::new(qualifier));
            SelectorKind::Qualified(tail)
        });
    let plain = member_name(ctx).map(SelectorKind::Name);
    choice_bp![
        filter.boxed(),
        apply.boxed(),
        at_form.boxed(),
        ns_form.boxed(),
        plain.boxed(),
    ]
}

/// Selector-kind parser after `..` (mirrors `postfix_dotdot`).
fn dotdot_selector<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, SelectorKind> {
    let at_form = kind_is(&TokenKind::At)
        .ignore_then(at_qualified_tail(ctx, self_expr.clone()))
        .map(SelectorKind::Qualified);
    let inner = choice_bp![at_form.boxed(), dot_selector(ctx, self_expr),];
    inner
        .map(|kind| SelectorKind::Descendants(Box::new(kind)))
        .boxed()
}

/// One postfix-step parser. `full` selects the call/postfix-`++`
/// tail over the `new`-operand (member-only) tail.
pub(crate) fn postfix_step<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>, full: bool) -> BP<'a, PostStep> {
    let dot = kind_is(&TokenKind::Dot)
        .then(dot_selector(ctx, self_expr.clone()))
        .map(|(tok, kind)| PostStep::Member(kind, tok.span))
        .boxed();
    let dotdot = kind_is(&TokenKind::DotDot)
        .then(dotdot_selector(ctx, self_expr.clone()))
        .map(|(tok, kind)| PostStep::Member(kind, tok.span))
        .boxed();
    let coloncolon = kind_is(&TokenKind::ColonColon)
        .ignore_then(qualified_tail(ctx, self_expr.clone(), false))
        .map(PostStep::QualifiedStep)
        .boxed();
    let index_recovery = recover_to_ident(self_expr.clone());
    let bracket = kind_is(&TokenKind::LBracket)
        .then(
            self_expr
                .clone()
                .recover_with(chumsky::recovery::via_parser(index_recovery)),
        )
        .then_ignore(super::decl::close_delimiter(
            TokenKind::RBracket,
            "rightbracket",
        ))
        .map(|(tok, idx)| PostStep::Member(SelectorKind::Computed(Box::new(idx)), tok.span))
        .boxed();
    let ordinary_close = expect_insert(ctx, TokenKind::RParen).ignored().boxed();
    let array_close = super::decl::close_paren();
    let close = custom::<_, &[Token], (), SpikeExtra>(move |inp| {
        if inp.state().array_depth > 0 {
            inp.parse(array_close.clone())
        } else {
            inp.parse(ordinary_close.clone())
        }
    });
    let call = kind_is(&TokenKind::LParen)
        .ignore_then(args_parser(ctx, self_expr.clone()))
        .then_ignore(close)
        .map(PostStep::Call)
        .boxed();
    let inc_dec = token_if("plusplus", |t| {
        matches!(t.kind, TokenKind::PlusPlus | TokenKind::MinusMinus) && !t.newline_before
    })
    .map(|tok| {
        let op = if matches!(tok.kind, TokenKind::PlusPlus) {
            UnOp::PostInc
        } else {
            UnOp::PostDec
        };
        PostStep::IncDec(op)
    })
    .boxed();
    custom::<_, &[Token], PostStep, SpikeExtra>(move |inp| {
        let which = peek_map(inp, |t| match t.kind {
            TokenKind::Dot => 1_u8,
            TokenKind::DotDot => 2,
            TokenKind::ColonColon => 3,
            TokenKind::LBracket => 4,
            TokenKind::LParen if full => 5,
            TokenKind::PlusPlus | TokenKind::MinusMinus if full && !t.newline_before => 6,
            _ => 0,
        })
        .unwrap_or(0);
        match which {
            1 => inp.parse(dot.clone()),
            2 => inp.parse(dotdot.clone()),
            3 => inp.parse(coloncolon.clone()),
            4 => inp.parse(bracket.clone()),
            5 => inp.parse(call.clone()),
            6 => inp.parse(inc_dec.clone()),
            _ => {
                let idx = cursor_index(inp);
                Err(SpikeError::expecting(SimpleSpan::from(idx..idx), "postfix"))
            }
        }
    })
    .boxed()
}

/// Push a block kind (mirrors `Parser::push_block`); rolled back
/// by combinator checkpoints when the enclosing parse rewinds.
pub(crate) fn push_block<'a>(kind: crate::parser::chumsky::tokens::BlockKind) -> BP<'a, ()> {
    empty::<_, SpikeExtra>()
        .try_map_with(move |(), extra| {
            extra.state().blocks.push(kind);
            Ok(())
        })
        .boxed()
}

/// Pop the innermost block kind (mirrors `Parser::pop_block`).
pub(crate) fn pop_block<'a>() -> BP<'a, ()> {
    empty::<_, SpikeExtra>()
        .try_map_with(|(), extra| {
            extra.state().blocks.pop();
            Ok(())
        })
        .boxed()
}
