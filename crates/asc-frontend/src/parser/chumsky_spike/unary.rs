//! Spike unary-prefix grammar (mirrors `parse_unary`): prefix
//! operator folds, pre-`++`/`--`, and bare `void`.

use super::primary::atom_parser;
use super::tokens::{choice_dyn, kind_is, peek_if, thru, token_if, Ctx, BP};
use crate::ast::{Expr, ExprKind, UnOp};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;

/// Prefix operators folded over the postfix atom.
#[derive(Clone, Copy)]
enum Prefix {
    Un(UnOp),
    Delete,
    Void,
}

pub(crate) fn unary_parser<'a>(
    ctx: &Ctx,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let atom = atom_parser(ctx, self_expr, stmt_b);
    let prefix_op = choice_dyn(vec![
        kind_is(&TokenKind::Minus)
            .map(|tok| (tok, Prefix::Un(UnOp::Neg)))
            .boxed(),
        kind_is(&TokenKind::Plus)
            .map(|tok| (tok, Prefix::Un(UnOp::Plus)))
            .boxed(),
        kind_is(&TokenKind::Bang)
            .map(|tok| (tok, Prefix::Un(UnOp::Not)))
            .boxed(),
        kind_is(&TokenKind::Tilde)
            .map(|tok| (tok, Prefix::Un(UnOp::BitNot)))
            .boxed(),
        kind_is(&TokenKind::KwTypeof)
            .map(|tok| (tok, Prefix::Un(UnOp::Typeof)))
            .boxed(),
        kind_is(&TokenKind::KwDelete)
            .map(|tok| (tok, Prefix::Delete))
            .boxed(),
        kind_is(&TokenKind::KwVoid)
            .map(|tok| (tok, Prefix::Void))
            .boxed(),
    ]);
    // No missing-operand recovery here: with zero prefix ops the
    // recovery would succeed empty at any terminator (breaking
    // empty argument lists and statement-level progress). Recovery
    // lives in the binary/assign/conditional rhs positions, where
    // an operator token was already consumed.
    let atom_for_fold = atom.clone();
    let fold_alt = prefix_op
        .repeated()
        .at_most(32)
        .collect::<Vec<_>>()
        .then(atom_for_fold)
        .map_with({
            let ctx = ctx.clone();
            move |(ops, operand): (Vec<(Token, Prefix)>, Expr), extra| {
                let end = extra.span().end;
                let mut acc = operand;
                for (tok, prefix) in ops.iter().rev() {
                    let span = thru(&ctx, tok.span, end);
                    let kind = match prefix {
                        Prefix::Un(op) => ExprKind::Unary {
                            op: *op,
                            operand: Box::new(acc),
                        },
                        Prefix::Delete => ExprKind::Delete(Box::new(acc)),
                        Prefix::Void => ExprKind::Void(Box::new(acc)),
                    };
                    acc = Expr::new(kind, span);
                }
                acc
            }
        });
    let void_bare = kind_is(&TokenKind::KwVoid)
        .then_ignore(peek_if("operand", |t| {
            matches!(
                t.kind,
                TokenKind::Comma | TokenKind::Semi | TokenKind::RParen
            )
        }))
        .map_with({
            let ctx = ctx.clone();
            move |tok: Token, extra| {
                let span = thru(&ctx, tok.span, extra.span().end);
                Expr::new(
                    ExprKind::Void(Box::new(Expr::new(ExprKind::Number("0".to_string()), span))),
                    span,
                )
            }
        });
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|unary| {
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
        .map_with({
            let ctx = ctx.clone();
            move |(tok, operand): (Token, Expr), extra| {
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
                    thru(&ctx, tok.span, extra.span().end),
                )
            }
        });
        // Alt order is error priority under the tie rule in
        // `SpikeError::merge`: the fold (leaf-phrased errors) is
        // last so same-position ties surface its message.
        choice_dyn(vec![void_bare.boxed(), inc_dec.boxed(), fold_alt.boxed()])
    })
    .boxed()
}
