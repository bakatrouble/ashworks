//! Spike postfix-step grammar (mirrors `parseFullPostfixExpressionPrime`
//! and the `new`-operand prime): member/descendant/qualified/
//! computed/call steps folded over an atom.

use super::primary::{at_qualified_tail, member_text, qualified_tail};
use super::tokens::{
    choice_dyn, expect_insert, is_member_name, kind_is, member_name, peek_if, peek_kind, thru,
    token_if, Ctx, BP,
};
use super::types::type_args;
use crate::ast::{Expr, ExprKind, Qualified, Selector, SelectorKind, UnOp};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

/// Argument list contents (after `(`): comma-separated expressions,
/// trailing comma tolerated (mirrors `Parser::parse_args`).
pub(crate) fn args_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Vec<Expr>> {
    let _ = ctx;
    self_expr
        .separated_by(kind_is(&TokenKind::Comma))
        .allow_trailing()
        .collect::<Vec<_>>()
        .boxed()
}

/// Array/vector element: an expression or an elision (`,,` → `null`
/// without consuming the comma; the separator consumes it).
pub(crate) fn element_parser<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    let elision = peek_if("comma", |t| matches!(t.kind, TokenKind::Comma)).map_with({
        let ctx = ctx.clone();
        move |tok: Token, extra| Expr::new(ExprKind::Null, thru(&ctx, tok.span, extra.span().end))
    });
    choice_dyn(vec![elision.boxed(), self_expr])
}

/// One postfix step outcome (the base expression is the fold input).
pub(crate) enum PostStep {
    Member(SelectorKind, crate::lexer::Span),
    QualifiedStep(Qualified),
    Call(Vec<Expr>),
    IncDec(UnOp),
}

pub(crate) fn apply_steps<'a>(
    ctx: &Ctx,
    atom: BP<'a, Expr>,
    step_parser: BP<'a, PostStep>,
) -> BP<'a, Expr> {
    atom.foldl_with(step_parser.repeated(), {
        let ctx = ctx.clone();
        move |lhs: Expr, step: PostStep, extra| {
            let end = extra.span().end;
            let start = lhs.span;
            match step {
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
            }
        }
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
    let ctx_ns = ctx.clone();
    let ns_name = token_if("identifier", is_member_name).map_with({
        let ctx = ctx.clone();
        move |tok: Token, extra| {
            Expr::new(
                ExprKind::Ident(member_text(&tok)),
                thru(&ctx, tok.span, extra.span().end),
            )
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
    let _ = ctx_ns;
    let plain = member_name(ctx).map(SelectorKind::Name);
    choice_dyn(vec![
        filter.boxed(),
        apply.boxed(),
        at_form.boxed(),
        ns_form.boxed(),
        plain.boxed(),
    ])
}

/// Selector-kind parser after `..` (mirrors `postfix_dotdot`).
fn dotdot_selector<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, SelectorKind> {
    let at_form = kind_is(&TokenKind::At)
        .ignore_then(at_qualified_tail(ctx, self_expr.clone()))
        .map(SelectorKind::Qualified);
    let inner = choice_dyn(vec![at_form.boxed(), dot_selector(ctx, self_expr)]);
    inner
        .map(|kind| SelectorKind::Descendants(Box::new(kind)))
        .boxed()
}

/// One postfix-step parser. `full` selects the call/postfix-`++`
/// tail over the `new`-operand (member-only) tail.
pub(crate) fn postfix_step<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>, full: bool) -> BP<'a, PostStep> {
    let dot = kind_is(&TokenKind::Dot)
        .then(dot_selector(ctx, self_expr.clone()))
        .map(|(tok, kind)| PostStep::Member(kind, tok.span));
    let dotdot = kind_is(&TokenKind::DotDot)
        .then(dotdot_selector(ctx, self_expr.clone()))
        .map(|(tok, kind)| PostStep::Member(kind, tok.span));
    let coloncolon = kind_is(&TokenKind::ColonColon)
        .ignore_then(qualified_tail(ctx, self_expr.clone(), false))
        .map(PostStep::QualifiedStep);
    let bracket = kind_is(&TokenKind::LBracket)
        .then(self_expr.clone())
        .then_ignore(expect_insert(ctx, TokenKind::RBracket))
        .map(|(tok, idx)| PostStep::Member(SelectorKind::Computed(Box::new(idx)), tok.span));
    let mut steps = vec![
        dot.boxed(),
        dotdot.boxed(),
        coloncolon.boxed(),
        bracket.boxed(),
    ];
    if full {
        let call = kind_is(&TokenKind::LParen)
            .ignore_then(args_parser(ctx, self_expr.clone()))
            .then_ignore(expect_insert(ctx, TokenKind::RParen))
            .map(PostStep::Call);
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
        });
        steps.push(call.boxed());
        steps.push(inc_dec.boxed());
    }
    choice_dyn(steps)
}
