//! Spike expression grammar (mirrors the hand parser's
//! `expr.rs`/`postfix.rs`/`primary.rs` subset), built as chumsky
//! precedence layers (`foldl_with`) over the shared token stream.
//! Recursion points use the boxed self-handle `self_expr`.

use super::tokens::{BP, Ctx, expect_insert, kind_is, thru};
use super::types::type_parser;
use super::unary::unary_parser;
use crate::ast::{AssignOp, BinOp, Expr, ExprKind, TypeExpression};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;
/// Build the full expression parser (assignment level).
pub(crate) fn expr_parser<'a>(ctx: &Ctx) -> BP<'a, Expr> {
    let parser = recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|expr| {
        let expr_b: BP<'a, Expr> = super::tokens::guarded(expr.boxed());
        let stmt_b = super::stmt::stmt_parser(ctx, expr_b.clone());
        expr_body(ctx, true, expr_b, stmt_b)
    })
    .boxed();
    super::tokens::guarded(parser)
}

/// Expression parser with `in` disabled as a binary operator (the
/// hand parser's `allow_in` flag while parsing a `for-in` binding
/// target). The statement parser referenced is the caller's own
/// handle, mirroring the hand parser's single mutable flag (nested
/// function bodies inside the target keep the flag cleared).
pub(crate) fn expr_parser_no_in<'a>(ctx: &Ctx, stmt_b: BP<'a, crate::ast::Stmt>) -> BP<'a, Expr> {
    let parser = recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|expr| {
        let expr_b: BP<'a, Expr> = super::tokens::guarded(expr.boxed());
        expr_body(ctx, false, expr_b, stmt_b.clone())
    })
    .boxed();
    super::tokens::guarded(parser)
}

fn expr_body<'a>(
    ctx: &Ctx,
    allow_in: bool,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let atom = unary_parser(ctx, self_expr.clone(), stmt_b);
    let binary = binary_parser(ctx, atom, allow_in);
    conditional_parser(ctx, binary, self_expr.clone())
        .then(assign_tail(ctx, self_expr.clone()).or_not())
        .map_with(
            |parts: (Expr, Option<(AssignOp, Expr)>), extra| match parts.1 {
                None => parts.0,
                Some((op, value)) => {
                    let end = extra.span().end;
                    let ctx = super::tokens::state_ctx(extra.state());
                    let start = parts.0.span;
                    Expr::new(
                        ExprKind::Assign {
                            op,
                            target: Box::new(parts.0),
                            value: Box::new(value),
                        },
                        thru(ctx, start, end),
                    )
                }
            },
        )
        .boxed()
}

fn assign_tail<'a>(_ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, (AssignOp, Expr)> {
    let op = super::tokens::token_if("assign", |t| {
        matches!(
            t.kind,
            TokenKind::Assign
                | TokenKind::PlusAssign
                | TokenKind::MinusAssign
                | TokenKind::StarAssign
                | TokenKind::SlashAssign
                | TokenKind::PercentAssign
                | TokenKind::AmpAssign
                | TokenKind::PipeAssign
                | TokenKind::CaretAssign
                | TokenKind::ShlAssign
                | TokenKind::ShrAssign
                | TokenKind::ShrUAssign
        )
    })
    .try_map(|tok, span| {
        Ok(match tok.kind {
            TokenKind::Assign => AssignOp::Eq,
            TokenKind::PlusAssign => AssignOp::Plus,
            TokenKind::MinusAssign => AssignOp::Minus,
            TokenKind::StarAssign => AssignOp::Star,
            TokenKind::SlashAssign => AssignOp::Slash,
            TokenKind::PercentAssign => AssignOp::Percent,
            TokenKind::AmpAssign => AssignOp::Amp,
            TokenKind::PipeAssign => AssignOp::Pipe,
            TokenKind::CaretAssign => AssignOp::Caret,
            TokenKind::ShlAssign => AssignOp::Shl,
            TokenKind::ShrAssign => AssignOp::Shr,
            TokenKind::ShrUAssign => AssignOp::ShrU,
            _ => return Err(super::SpikeError::expecting(span, "assign")),
        })
    })
    .boxed();
    op.then(self_expr.recover_with(chumsky::recovery::via_parser(
        super::recover_spike::any_missing_operand(),
    )))
    .boxed()
}

fn conditional_parser<'a>(ctx: &Ctx, cond: BP<'a, Expr>, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|alt| {
        let alt_b: BP<'a, Expr> = super::tokens::guarded(alt.boxed());
        let then_expr = self_expr
            .clone()
            .recover_with(chumsky::recovery::via_parser(
                super::recover_spike::missing_operand_expr(ctx),
            ));
        let tail = kind_is(&TokenKind::Question)
            .ignore_then(then_expr)
            .then(expect_insert(ctx, TokenKind::Colon).ignore_then(alt_b));
        cond.clone()
            .then(tail.or_not())
            .map_with(|parts: (Expr, Option<(Expr, Expr)>), extra| match parts.1 {
                None => parts.0,
                Some((then_branch, else_branch)) => {
                    let end = extra.span().end;
                    let ctx = super::tokens::state_ctx(extra.state());
                    let start = parts.0.span;
                    Expr::new(
                        ExprKind::Conditional {
                            cond: Box::new(parts.0),
                            then_branch: Box::new(then_branch),
                            else_branch: Box::new(else_branch),
                        },
                        thru(ctx, start, end),
                    )
                }
            })
    })
    .boxed()
}

/// One binary-operator token class (exemplar + AST operator).
#[derive(Clone, Copy)]
enum BinCmd {
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    EqEq,
    EqEqEq,
    BangEq,
    BangEqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Shl,
    Shr,
    ShrU,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    In,
}

impl BinCmd {
    fn op(self) -> BinOp {
        match self {
            Self::Or => BinOp::Or,
            Self::And => BinOp::And,
            Self::BitOr => BinOp::BitOr,
            Self::BitXor => BinOp::BitXor,
            Self::BitAnd => BinOp::BitAnd,
            Self::EqEq => BinOp::EqEq,
            Self::EqEqEq => BinOp::EqEqEq,
            Self::BangEq => BinOp::BangEq,
            Self::BangEqEq => BinOp::BangEqEq,
            Self::Lt => BinOp::Lt,
            Self::LtEq => BinOp::LtEq,
            Self::Gt => BinOp::Gt,
            Self::GtEq => BinOp::GtEq,
            Self::Shl => BinOp::Shl,
            Self::Shr => BinOp::Shr,
            Self::ShrU => BinOp::ShrU,
            Self::Add => BinOp::Add,
            Self::Sub => BinOp::Sub,
            Self::Mul => BinOp::Mul,
            Self::Div => BinOp::Div,
            Self::Mod => BinOp::Mod,
            Self::In => BinOp::In,
        }
    }
}

/// Binary operator table (precedence 1 = weakest, 11 = strongest).
fn bin_op(kind: &TokenKind, allow_in: bool) -> Option<(BinCmd, u8)> {
    Some(match kind {
        TokenKind::PipePipe => (BinCmd::Or, 1),
        TokenKind::AmpAmp => (BinCmd::And, 2),
        TokenKind::Pipe => (BinCmd::BitOr, 3),
        TokenKind::Caret => (BinCmd::BitXor, 4),
        TokenKind::Amp => (BinCmd::BitAnd, 5),
        TokenKind::EqEq => (BinCmd::EqEq, 6),
        TokenKind::EqEqEq => (BinCmd::EqEqEq, 6),
        TokenKind::BangEq => (BinCmd::BangEq, 6),
        TokenKind::BangEqEq => (BinCmd::BangEqEq, 6),
        TokenKind::Lt => (BinCmd::Lt, 8),
        TokenKind::LtEq => (BinCmd::LtEq, 8),
        TokenKind::Gt => (BinCmd::Gt, 8),
        TokenKind::GtEq => (BinCmd::GtEq, 8),
        TokenKind::KwIn if allow_in => (BinCmd::In, 8),
        TokenKind::Shl => (BinCmd::Shl, 9),
        TokenKind::Shr => (BinCmd::Shr, 9),
        TokenKind::ShrU => (BinCmd::ShrU, 9),
        TokenKind::Plus => (BinCmd::Add, 10),
        TokenKind::Minus => (BinCmd::Sub, 10),
        TokenKind::Star => (BinCmd::Mul, 11),
        TokenKind::Slash => (BinCmd::Div, 11),
        TokenKind::Percent => (BinCmd::Mod, 11),
        _ => return None,
    })
}

/// Which cast/test operator a relational tail saw.
#[derive(Clone, Copy)]
enum CastKind {
    As,
    Is,
    InstanceOf,
}

fn cast_kind(kind: &TokenKind) -> Option<CastKind> {
    match kind {
        TokenKind::KwAs => Some(CastKind::As),
        TokenKind::KwIs => Some(CastKind::Is),
        TokenKind::KwInstanceof => Some(CastKind::InstanceOf),
        _ => None,
    }
}

struct BinOperands<'a> {
    atom: BP<'a, Expr>,
    rhs: BP<'a, Expr>,
    cast_type: BP<'a, TypeExpression>,
    allow_in: bool,
}

fn parse_bin_expr<'a>(
    inp: &mut chumsky::input::InputRef<'a, '_, &'a [Token], super::tokens::SpikeExtra>,
    ctx: &Ctx,
    ops: &BinOperands<'a>,
    min_prec: u8,
    recover_first: bool,
) -> Result<Expr, super::SpikeError> {
    let first = if recover_first {
        ops.rhs.clone()
    } else {
        ops.atom.clone()
    };
    let mut lhs = inp.parse(first)?;
    loop {
        let has_pending = inp.state().pending.last().is_some();
        let op = if has_pending {
            inp.state()
                .pending
                .last()
                .and_then(|t| bin_op(&t.kind, ops.allow_in))
        } else {
            inp.peek_ref().and_then(|t| bin_op(&t.kind, ops.allow_in))
        };
        if let Some((cmd, prec)) = op {
            if prec < min_prec {
                break;
            }
            let before = inp.cursor();
            super::tokens::take_next(inp);
            let rhs = parse_bin_expr(inp, ctx, ops, prec + 1, true)?;
            let end = inp.span_since(&before).end;
            let span = thru(ctx, lhs.span, end);
            lhs = Expr::new(
                ExprKind::Binary {
                    op: cmd.op(),
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
                span,
            );
            continue;
        }
        let cast = if has_pending {
            inp.state().pending.last().and_then(|t| cast_kind(&t.kind))
        } else {
            inp.peek_ref().and_then(|t| cast_kind(&t.kind))
        };
        if let Some(cast) = cast {
            if 7 < min_prec {
                break;
            }
            let before = inp.cursor();
            super::tokens::take_next(inp);
            let ty = inp.parse(ops.cast_type.clone())?;
            let end = inp.span_since(&before).end;
            let span = thru(ctx, lhs.span, end);
            let kind = match cast {
                CastKind::As => ExprKind::As {
                    value: Box::new(lhs),
                    ty,
                },
                CastKind::Is => ExprKind::Is {
                    value: Box::new(lhs),
                    ty,
                },
                CastKind::InstanceOf => ExprKind::InstanceOf {
                    value: Box::new(lhs),
                    ty,
                },
            };
            lhs = Expr::new(kind, span);
            continue;
        }
        break;
    }
    Ok(lhs)
}

fn binary_parser<'a>(ctx: &Ctx, atom: BP<'a, Expr>, allow_in: bool) -> BP<'a, Expr> {
    let atom = atom.clone();
    let rhs_operand = atom
        .clone()
        .recover_with(chumsky::recovery::via_parser(
            super::recover_spike::missing_operand_expr(ctx),
        ))
        .boxed();
    let cast_type = type_parser(ctx, false);
    let ops = BinOperands {
        atom,
        rhs: rhs_operand,
        cast_type,
        allow_in,
    };
    custom::<_, &[Token], Expr, super::tokens::SpikeExtra>(move |inp| {
        let ctx = super::tokens::state_ctx(inp.state()).clone();
        parse_bin_expr(inp, &ctx, &ops, 1, false)
    })
    .boxed()
}
