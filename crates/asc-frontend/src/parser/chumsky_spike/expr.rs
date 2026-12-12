//! Spike expression grammar (mirrors the hand parser's
//! `expr.rs`/`postfix.rs`/`primary.rs` subset), built as chumsky
//! precedence layers (`foldl_with`) over the shared token stream.
//! Recursion points use the boxed self-handle `self_expr`.

use super::tokens::{choice_dyn, expect_insert, kind_is, thru, Ctx, BP};
use super::types::type_parser;
use super::unary::unary_parser;
use crate::ast::{AssignOp, BinOp, Expr, ExprKind, TypeExpression};
use crate::lexer::{Token, TokenKind};
use chumsky::prelude::*;
/// Build the full expression parser (assignment level).
pub(crate) fn expr_parser<'a>(ctx: &Ctx) -> BP<'a, Expr> {
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|expr| {
        let expr_b: BP<'a, Expr> = super::tokens::guarded(expr.boxed());
        let stmt_b = super::stmt::stmt_parser(ctx, expr_b.clone());
        expr_body(ctx, true, expr_b, stmt_b)
    })
    .boxed()
}

/// Expression parser with `in` disabled as a binary operator (the
/// hand parser's `allow_in` flag while parsing a `for-in` binding
/// target). The statement parser referenced is the caller's own
/// handle, mirroring the hand parser's single mutable flag (nested
/// function bodies inside the target keep the flag cleared).
pub(crate) fn expr_parser_no_in<'a>(ctx: &Ctx, stmt_b: BP<'a, crate::ast::Stmt>) -> BP<'a, Expr> {
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|expr| {
        let expr_b: BP<'a, Expr> = super::tokens::guarded(expr.boxed());
        expr_body(ctx, false, expr_b, stmt_b.clone())
    })
    .boxed()
}

fn expr_body<'a>(
    ctx: &Ctx,
    allow_in: bool,
    self_expr: BP<'a, Expr>,
    stmt_b: BP<'a, crate::ast::Stmt>,
) -> BP<'a, Expr> {
    let atom = unary_parser(ctx, self_expr.clone(), stmt_b);
    let mul = binary_layer(ctx, atom, &[BinCmd::Mul, BinCmd::Div, BinCmd::Mod]);
    let add = binary_layer(ctx, mul, &[BinCmd::Add, BinCmd::Sub]);
    let shift = binary_layer(ctx, add, &[BinCmd::Shl, BinCmd::Shr, BinCmd::ShrU]);
    let rel = relational_parser(ctx, shift, allow_in);
    let eq = binary_layer(
        ctx,
        rel,
        &[
            BinCmd::EqEq,
            BinCmd::EqEqEq,
            BinCmd::BangEq,
            BinCmd::BangEqEq,
        ],
    );
    let and = binary_layer(
        ctx,
        binary_layer(
            ctx,
            binary_layer(
                ctx,
                binary_layer(ctx, eq, &[BinCmd::BitAnd]),
                &[BinCmd::BitXor],
            ),
            &[BinCmd::BitOr],
        ),
        &[BinCmd::And],
    );
    let or = binary_layer(ctx, and, &[BinCmd::Or]);
    conditional_parser(ctx, or, self_expr.clone())
        .then(assign_tail(ctx, self_expr.clone()).or_not())
        .map_with({
            let ctx = ctx.clone();
            move |parts: (Expr, Option<(AssignOp, Expr)>), extra| match parts.1 {
                None => parts.0,
                Some((op, value)) => {
                    let start = parts.0.span;
                    Expr::new(
                        ExprKind::Assign {
                            op,
                            target: Box::new(parts.0),
                            value: Box::new(value),
                        },
                        thru(&ctx, start, extra.span().end),
                    )
                }
            }
        })
        .boxed()
}

fn assign_tail<'a>(ctx: &Ctx, self_expr: BP<'a, Expr>) -> BP<'a, (AssignOp, Expr)> {
    let op = choice_dyn(vec![
        kind_is(&TokenKind::Assign).to(AssignOp::Eq).boxed(),
        kind_is(&TokenKind::PlusAssign).to(AssignOp::Plus).boxed(),
        kind_is(&TokenKind::MinusAssign).to(AssignOp::Minus).boxed(),
        kind_is(&TokenKind::StarAssign).to(AssignOp::Star).boxed(),
        kind_is(&TokenKind::SlashAssign).to(AssignOp::Slash).boxed(),
        kind_is(&TokenKind::PercentAssign)
            .to(AssignOp::Percent)
            .boxed(),
        kind_is(&TokenKind::AmpAssign).to(AssignOp::Amp).boxed(),
        kind_is(&TokenKind::PipeAssign).to(AssignOp::Pipe).boxed(),
        kind_is(&TokenKind::CaretAssign).to(AssignOp::Caret).boxed(),
        kind_is(&TokenKind::ShlAssign).to(AssignOp::Shl).boxed(),
        kind_is(&TokenKind::ShrAssign).to(AssignOp::Shr).boxed(),
        kind_is(&TokenKind::ShrUAssign).to(AssignOp::ShrU).boxed(),
    ]);
    op.then(self_expr.recover_with(chumsky::recovery::via_parser(
        super::postfix::missing_operand_expr(ctx),
    )))
    .boxed()
}

fn conditional_parser<'a>(ctx: &Ctx, cond: BP<'a, Expr>, self_expr: BP<'a, Expr>) -> BP<'a, Expr> {
    recursive::<'a, 'a, &'a [Token], Expr, super::tokens::SpikeExtra, _, _>(|alt| {
        let alt_b: BP<'a, Expr> = super::tokens::guarded(alt.boxed());
        let then_expr = self_expr
            .clone()
            .recover_with(chumsky::recovery::via_parser(
                super::postfix::missing_operand_expr(ctx),
            ));
        let tail = kind_is(&TokenKind::Question)
            .ignore_then(then_expr)
            .then(expect_insert(ctx, TokenKind::Colon).ignore_then(alt_b));
        cond.clone().then(tail.or_not()).map_with({
            let ctx = ctx.clone();
            move |parts: (Expr, Option<(Expr, Expr)>), extra| match parts.1 {
                None => parts.0,
                Some((then_branch, else_branch)) => {
                    let start = parts.0.span;
                    Expr::new(
                        ExprKind::Conditional {
                            cond: Box::new(parts.0),
                            then_branch: Box::new(then_branch),
                            else_branch: Box::new(else_branch),
                        },
                        thru(&ctx, start, extra.span().end),
                    )
                }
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
    fn exemplar(self) -> TokenKind {
        match self {
            Self::Or => TokenKind::PipePipe,
            Self::And => TokenKind::AmpAmp,
            Self::BitOr => TokenKind::Pipe,
            Self::BitXor => TokenKind::Caret,
            Self::BitAnd => TokenKind::Amp,
            Self::EqEq => TokenKind::EqEq,
            Self::EqEqEq => TokenKind::EqEqEq,
            Self::BangEq => TokenKind::BangEq,
            Self::BangEqEq => TokenKind::BangEqEq,
            Self::Lt => TokenKind::Lt,
            Self::LtEq => TokenKind::LtEq,
            Self::Gt => TokenKind::Gt,
            Self::GtEq => TokenKind::GtEq,
            Self::Shl => TokenKind::Shl,
            Self::Shr => TokenKind::Shr,
            Self::ShrU => TokenKind::ShrU,
            Self::Add => TokenKind::Plus,
            Self::Sub => TokenKind::Minus,
            Self::Mul => TokenKind::Star,
            Self::Div => TokenKind::Slash,
            Self::Mod => TokenKind::Percent,
            Self::In => TokenKind::KwIn,
        }
    }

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

fn binary_layer<'a>(ctx: &Ctx, sub: BP<'a, Expr>, ops: &[BinCmd]) -> BP<'a, Expr> {
    let op_parsers: Vec<BP<'a, BinCmd>> = ops
        .iter()
        .map(|cmd| kind_is(&cmd.exemplar()).to(*cmd).boxed())
        .collect();
    let op = choice_dyn(op_parsers);
    let rhs = sub.clone().recover_with(chumsky::recovery::via_parser(
        super::postfix::missing_operand_expr(ctx),
    ));
    sub.foldl_with(op.then(rhs).repeated().at_most(256), {
        let ctx = ctx.clone();
        move |lhs: Expr, (cmd, rhs): (BinCmd, Expr), extra| {
            let start = lhs.span;
            Expr::new(
                ExprKind::Binary {
                    op: cmd.op(),
                    left: Box::new(lhs),
                    right: Box::new(rhs),
                },
                thru(&ctx, start, extra.span().end),
            )
        }
    })
    .boxed()
}

/// Which cast/test operator a relational tail saw.
#[derive(Clone, Copy)]
enum CastKind {
    As,
    Is,
    InstanceOf,
}

fn relational_parser<'a>(ctx: &Ctx, shift: BP<'a, Expr>, allow_in: bool) -> BP<'a, Expr> {
    let mut cmds = vec![BinCmd::Lt, BinCmd::LtEq, BinCmd::Gt, BinCmd::GtEq];
    if allow_in {
        cmds.push(BinCmd::In);
    }
    let rel = binary_layer(ctx, shift, &cmds);
    let cast_op = choice_dyn(vec![
        kind_is(&TokenKind::KwAs).to(CastKind::As).boxed(),
        kind_is(&TokenKind::KwIs).to(CastKind::Is).boxed(),
        kind_is(&TokenKind::KwInstanceof)
            .to(CastKind::InstanceOf)
            .boxed(),
    ]);
    rel.foldl_with(
        cast_op
            .then(type_parser(ctx, false))
            .repeated()
            .at_most(256),
        {
            let ctx = ctx.clone();
            move |lhs: Expr, (cast, ty): (CastKind, TypeExpression), extra| {
                let start = lhs.span;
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
                Expr::new(kind, thru(&ctx, start, extra.span().end))
            }
        },
    )
    .boxed()
}
