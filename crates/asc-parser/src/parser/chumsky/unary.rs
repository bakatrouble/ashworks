//! Spike unary-prefix grammar (mirrors `parse_unary`): prefix
//! operator folds, pre-`++`/`--`, and bare `void`.

use super::primary::atom_parser;
use super::tokens::{
    BP, Ctx, SpikeExtra, choice_bp, cursor_index, kind_is, peek_if, peek_map, peek_span, take_next,
    thru, token_if,
};
use crate::ast::{Expr, ExprKind, UnOp};
use crate::lexer::{Token, TokenKind};
use crate::parser::chumsky::tokens::MAX_PARSE_DEPTH;
use chumsky::prelude::*;

/// Prefix operators folded over the postfix atom.
#[derive(Clone, Copy)]
enum Prefix {
    Un(UnOp),
    Delete,
    Void,
}

fn prefix_kind(kind: &TokenKind) -> Option<Prefix> {
    Some(match kind {
        TokenKind::Minus => Prefix::Un(UnOp::Neg),
        TokenKind::Plus => Prefix::Un(UnOp::Plus),
        TokenKind::Bang => Prefix::Un(UnOp::Not),
        TokenKind::Tilde => Prefix::Un(UnOp::BitNot),
        TokenKind::KwTypeof => Prefix::Un(UnOp::Typeof),
        TokenKind::KwDelete => Prefix::Delete,
        TokenKind::KwVoid => Prefix::Void,
        _ => return None,
    })
}

pub(crate) fn unary_parser<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let atom = atom_parser(ctx, self_expr, stmt_b);
    // Missing-operand recovery belongs after a committed operator, not here.
    let fold_alt = {
        let atom = atom.clone();
        custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
            let ctx = super::tokens::state_ctx(inp.state()).clone();
            let mut ops = Vec::new();
            let remaining = MAX_PARSE_DEPTH
                .saturating_sub(inp.state().depth)
                .saturating_add(1) as usize;
            while ops.len() < remaining {
                let Some(prefix) = peek_map(inp, |t| prefix_kind(&t.kind)).flatten() else {
                    break;
                };
                let span = peek_span(inp);
                take_next(inp);
                ops.push((span, prefix));
            }
            if !ops.is_empty() && ops.len() == remaining {
                return Err(super::tokens::chain_depth_error(inp));
            }
            let operand = inp.parse(atom.clone())?;
            let end = cursor_index(inp);
            let mut acc = operand;
            for (span, prefix) in ops.into_iter().rev() {
                let span = thru(&ctx, span, end);
                let kind = match prefix {
                    Prefix::Un(op) => ExprKind::Unary {
                        op,
                        operand: Box::new(acc),
                    },
                    Prefix::Delete => ExprKind::Delete(Box::new(acc)),
                    Prefix::Void => ExprKind::Void(Box::new(acc)),
                };
                acc = Expr::new(kind, span);
            }
            Ok(acc)
        })
        .boxed()
    };
    let void_bare = kind_is(&TokenKind::KwVoid)
        .then_ignore(peek_if("operand", |t| {
            matches!(
                t.kind,
                TokenKind::Comma | TokenKind::Semi | TokenKind::RParen
            )
        }))
        .map_with(|tok, extra| {
            let span = super::tokens::thru_extra(extra, tok.span);
            Expr::new(
                ExprKind::Void(Box::new(Expr::new(ExprKind::Number("0".to_string()), span))),
                span,
            )
        });
    recursive::<'a, 'a, &'a [Token], Expr, SpikeExtra, _, _>(|unary| {
        let unary_b: BP<'a, Expr> = super::tokens::guarded(unary.boxed());
        let inc_dec = token_if("identifier", |t| {
            matches!(t.kind, TokenKind::PlusPlus | TokenKind::MinusMinus)
        })
        .then_ignore(peek_if("identifier", |t| {
            matches!(
                t.kind,
                TokenKind::Ident(_) | TokenKind::KwThis | TokenKind::KwSuper
            )
        }))
        .then(unary_b)
        .map_with(|(tok, operand): (super::tokens::Tok<'_>, Expr), extra| {
            let op = if matches!(tok.kind, TokenKind::PlusPlus) {
                UnOp::PreInc
            } else {
                UnOp::PreDec
            };
            Expr::new(
                ExprKind::Unary {
                    op,
                    operand: Box::new(operand),
                },
                super::tokens::thru_extra(extra, tok.span),
            )
        });
        let void_choice = choice_bp![void_bare, fold_alt.clone()];
        // Dispatch on the first token so ordinary atoms do not pay for
        // failed void/inc-dec/prefix probes and their alt errors.
        custom::<_, &[Token], Expr, SpikeExtra>(move |inp| {
            let kind = peek_map(inp, |t| match &t.kind {
                TokenKind::KwVoid => 0_u8,
                TokenKind::PlusPlus | TokenKind::MinusMinus => 1,
                _ => 2,
            });
            match kind {
                Some(0) => inp.parse(void_choice.clone()),
                Some(1) => inp.parse(inc_dec.clone()),
                _ => inp.parse(fold_alt.clone()),
            }
        })
    })
    .boxed()
}
