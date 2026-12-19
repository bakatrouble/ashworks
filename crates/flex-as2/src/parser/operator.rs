//! Binary/unary operator precedence rotation (upstream algorithm).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/operator.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): the winnow
//! `binary_operator` token parser is replaced by the pure
//! `from_operator_token` table; the rotation functions
//! (`expr_for_binary_operator`, `expr_for_unary_operator`,
//! `should_swap`, precedence levels) are unchanged — they are what
//! makes the ported parser produce upstream-identical trees on the
//! `op_precedence` sample family.

use crate::ast::{BinaryOperator, Expr, ExprKind, UnaryOperator};
use crate::span::Span;
use crate::tokens::Operator;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum OperatorPrecedence {
    MulDivMod,
    AddSub,
    BitShifts,
    Comparison,
    Equality,
    BitMath,
    Logic,
    Other,
    Assignment,
}

impl BinaryOperator {
    fn should_swap(left: BinaryOperator, right: BinaryOperator) -> bool {
        match right.precedence().cmp(&left.precedence()) {
            Ordering::Greater => true,
            Ordering::Equal if left.precedence() < OperatorPrecedence::Other => true,
            _ => false,
        }
    }

    fn precedence(self) -> OperatorPrecedence {
        match self {
            BinaryOperator::Multiply | BinaryOperator::Divide | BinaryOperator::Modulo => {
                OperatorPrecedence::MulDivMod
            }
            BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::StringAdd => {
                OperatorPrecedence::AddSub
            }
            BinaryOperator::BitShiftRight
            | BinaryOperator::BitShiftLeft
            | BinaryOperator::BitShiftRightUnsigned => OperatorPrecedence::BitShifts,
            BinaryOperator::LessThan
            | BinaryOperator::LessThanEqual
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterThanEqual
            | BinaryOperator::StringLessThan
            | BinaryOperator::StringGreaterThan
            | BinaryOperator::StringGreaterThanEqual
            | BinaryOperator::StringLessThanEqual
            | BinaryOperator::InstanceOf => OperatorPrecedence::Comparison,
            BinaryOperator::Equal
            | BinaryOperator::StrictEqual
            | BinaryOperator::NotEqual
            | BinaryOperator::StrictNotEqual
            | BinaryOperator::StringEqual
            | BinaryOperator::StringNotEqual => OperatorPrecedence::Equality,
            BinaryOperator::BitAnd | BinaryOperator::BitOr | BinaryOperator::BitXor => {
                OperatorPrecedence::BitMath
            }
            BinaryOperator::LogicalOr
            | BinaryOperator::LogicalAnd
            | BinaryOperator::BooleanAnd
            | BinaryOperator::BooleanOr => OperatorPrecedence::Logic,
            BinaryOperator::Assign
            | BinaryOperator::AddAssign
            | BinaryOperator::SubAssign
            | BinaryOperator::DivideAssign
            | BinaryOperator::MultiplyAssign
            | BinaryOperator::ModuloAssign
            | BinaryOperator::BitAndAssign
            | BinaryOperator::BitOrAssign
            | BinaryOperator::BitXorAssign
            | BinaryOperator::BitShiftLeftAssign
            | BinaryOperator::BitShiftRightAssign
            | BinaryOperator::BitShiftRightUnsignedAssign => OperatorPrecedence::Assignment,
        }
    }
}

pub(crate) fn expr_for_binary_operator<'i>(
    op: BinaryOperator,
    a: Box<Expr<'i>>,
    b: Box<Expr<'i>>,
) -> Expr<'i> {
    match *b {
        Expr {
            value: ExprKind::Ternary { condition, yes, no },
            ..
        } if op.precedence() != OperatorPrecedence::Assignment => Expr::new(
            Span::encompassing(condition.span, no.span),
            ExprKind::Ternary {
                condition: Box::new(expr_for_binary_operator(op, a, condition)),
                yes,
                no,
            },
        ),
        Expr {
            value: ExprKind::BinaryOperator(bop, ba, bb),
            ..
        } if BinaryOperator::should_swap(op, bop) => {
            let new_left = Box::new(expr_for_binary_operator(op, a, ba));
            Expr::new(
                Span::encompassing(new_left.span, bb.span),
                ExprKind::BinaryOperator(bop, new_left, bb),
            )
        }
        _ => Expr::new(
            Span::encompassing(a.span, b.span),
            ExprKind::BinaryOperator(op, a, b),
        ),
    }
}

pub(crate) fn expr_for_unary_operator(
    op: UnaryOperator,
    expr: Box<Expr<'_>>,
    op_span: Span,
) -> Expr<'_> {
    match *expr {
        Expr {
            value: ExprKind::BinaryOperator(binary_op, a, b),
            ..
        } => {
            let new_left = Box::new(expr_for_unary_operator(op, a, op_span));
            Expr::new(
                Span::encompassing(new_left.span, b.span),
                ExprKind::BinaryOperator(binary_op, new_left, b),
            )
        }
        Expr {
            value: ExprKind::Ternary { condition, yes, no },
            ..
        } => {
            let new_condition = Box::new(expr_for_unary_operator(op, condition, op_span));
            Expr::new(
                Span::encompassing(new_condition.span, no.span),
                ExprKind::Ternary {
                    condition: new_condition,
                    yes,
                    no,
                },
            )
        }
        _ => Expr::new(
            Span::encompassing(op_span, expr.span),
            ExprKind::UnaryOperator(op, expr),
        ),
    }
}

/// Map an operator token to its binary-operator AST meaning.
/// `None` for tokens that are not binary operators upstream
/// (`++`, `--`, `~`, `!`) — the caller reports a parse error.
#[must_use]
pub fn from_operator_token(operator: Operator) -> Option<BinaryOperator> {
    Some(match operator {
        Operator::Add => BinaryOperator::Add,
        Operator::Assign => BinaryOperator::Assign,
        Operator::AddAssign => BinaryOperator::AddAssign,
        Operator::Sub => BinaryOperator::Sub,
        Operator::SubAssign => BinaryOperator::SubAssign,
        Operator::Divide => BinaryOperator::Divide,
        Operator::DivideAssign => BinaryOperator::DivideAssign,
        Operator::Multiply => BinaryOperator::Multiply,
        Operator::MultiplyAssign => BinaryOperator::MultiplyAssign,
        Operator::Modulo => BinaryOperator::Modulo,
        Operator::ModuloAssign => BinaryOperator::ModuloAssign,
        Operator::BitAnd => BinaryOperator::BitAnd,
        Operator::BitOr => BinaryOperator::BitOr,
        Operator::BitXor => BinaryOperator::BitXor,
        Operator::BitShiftLeft => BinaryOperator::BitShiftLeft,
        Operator::BitShiftRight => BinaryOperator::BitShiftRight,
        Operator::BitShiftRightUnsigned => BinaryOperator::BitShiftRightUnsigned,
        Operator::BitAndAssign => BinaryOperator::BitAndAssign,
        Operator::BitOrAssign => BinaryOperator::BitOrAssign,
        Operator::BitXorAssign => BinaryOperator::BitXorAssign,
        Operator::BitShiftLeftAssign => BinaryOperator::BitShiftLeftAssign,
        Operator::BitShiftRightAssign => BinaryOperator::BitShiftRightAssign,
        Operator::BitShiftRightUnsignedAssign => BinaryOperator::BitShiftRightUnsignedAssign,
        Operator::Equal => BinaryOperator::Equal,
        Operator::StrictEqual => BinaryOperator::StrictEqual,
        Operator::NotEqual => BinaryOperator::NotEqual,
        Operator::StrictNotEqual => BinaryOperator::StrictNotEqual,
        Operator::LessThan => BinaryOperator::LessThan,
        Operator::LessThanEqual => BinaryOperator::LessThanEqual,
        Operator::GreaterThan => BinaryOperator::GreaterThan,
        Operator::GreaterThanEqual => BinaryOperator::GreaterThanEqual,
        Operator::LogicalAnd => BinaryOperator::LogicalAnd,
        Operator::LogicalOr => BinaryOperator::LogicalOr,
        _ => return None,
    })
}

/// Rewrite the leftmost leaf of a binary/ternary spine with
/// `rewriter` (upstream `rewrite_leftmost_expr`, used by the
/// `typeof`/`delete`/`void` prefix productions).
pub(crate) fn rewrite_leftmost_expr<'i, R>(target: &mut Expr<'i>, rewriter: R)
where
    R: FnOnce(Expr<'i>) -> Expr<'i>,
{
    let mut expr: &mut Expr = target;

    loop {
        match expr {
            Expr {
                value: ExprKind::BinaryOperator(_op, left, _right),
                ..
            } => expr = left,
            Expr {
                value: ExprKind::Ternary { condition, .. },
                ..
            } => expr = condition,
            _ => break,
        }
    }

    // Temporarily replaces it with something else, to appease the borrow checker
    *expr = rewriter(std::mem::replace(
        expr,
        Expr {
            span: Span::default(),
            value: ExprKind::Constant(crate::ast::ConstantKind::Integer(0)),
        },
    ));
    let new_expr_span = expr.span;
    target.span = Span::encompassing(target.span, new_expr_span);
}
