// SPDX-License-Identifier: LGPL-3.0-or-later
//! Binary-operation node construction for
//! [`BinaryOpItemBase`] token fragments (split from
//! `mod` for the layout limit).

use ash_ast::as2::ast::{BinaryOperator, Expr as As2Expr, ExprKind as As2ExprKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{BinOp as As3BinOp, Expr as As3Expr, ExprKind as As3ExprKind};

use crate::graph::item_arena::ItemRc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::token_render::as3_type_ref;

/// One operand as an AS3 expression (empty placeholder
/// when the child is missing, parenthesized when the
/// Java parenthesis rule applies).
pub fn binary_side_as3(
    child: Option<&ItemRc>,
    shared: &SharedContext,
    state: &RenderState,
    wrap: bool,
) -> As3Expr {
    let expr = child.map_or_else(
        || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        |item| item.tokens(shared, state).expr_as3(),
    );
    if wrap {
        As3Expr::spanless(As3ExprKind::Paren(vec![expr]))
    } else {
        expr
    }
}

/// One operand as an AS2 expression (empty placeholder
/// when the child is missing, parenthesized when the
/// Java parenthesis rule applies).
pub fn binary_side_as2(
    child: Option<&ItemRc>,
    shared: &SharedContext,
    state: &RenderState,
    wrap: bool,
) -> As2Expr {
    let expr = child.map_or_else(
        || As2Expr::placeholder(String::new()),
        |item| item.tokens(shared, state).expr_as2(),
    );
    if wrap {
        As2Spanned::new(As2Span::default(), As2ExprKind::Parenthesis(Box::new(expr)))
    } else {
        expr
    }
}

/// AS3 binary node for a typed operator (word operators
/// with no AS3 form ride as one placeholder carrying
/// the legacy binary text).
pub(super) fn as3_binary_node(operator: BinaryOperator, left: As3Expr, right: As3Expr) -> As3Expr {
    match operator {
        BinaryOperator::As => As3Expr::spanless(As3ExprKind::As {
            value: Box::new(left),
            ty: as3_type_ref(&ItemTokens::as3_expr(right).render_as3()),
        }),
        BinaryOperator::Is => As3Expr::spanless(As3ExprKind::Is {
            value: Box::new(left),
            ty: as3_type_ref(&ItemTokens::as3_expr(right).render_as3()),
        }),
        BinaryOperator::InstanceOf => As3Expr::spanless(As3ExprKind::InstanceOf {
            value: Box::new(left),
            ty: as3_type_ref(&ItemTokens::as3_expr(right).render_as3()),
        }),
        _ => match as3_binop(operator) {
            Some(op) => As3Expr::spanless(As3ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }),
            None => As3Expr::spanless(As3ExprKind::Placeholder(format!(
                "{} {} {}",
                ItemTokens::as3_expr(left.clone()).render_as3(),
                operator.text(),
                ItemTokens::as3_expr(right).render_as3()
            ))),
        },
    }
}

/// Symbolic AS3 binary operator for a typed operator
/// (`None` for word/assignment forms with no AS3
/// binary spelling).
fn as3_binop(operator: BinaryOperator) -> Option<As3BinOp> {
    Some(match operator {
        BinaryOperator::Add => As3BinOp::Add,
        BinaryOperator::Sub => As3BinOp::Sub,
        BinaryOperator::Multiply => As3BinOp::Mul,
        BinaryOperator::Divide => As3BinOp::Div,
        BinaryOperator::Modulo => As3BinOp::Mod,
        BinaryOperator::BitShiftLeft => As3BinOp::Shl,
        BinaryOperator::BitShiftRight => As3BinOp::Shr,
        BinaryOperator::BitShiftRightUnsigned => As3BinOp::ShrU,
        BinaryOperator::BitAnd => As3BinOp::BitAnd,
        BinaryOperator::BitOr => As3BinOp::BitOr,
        BinaryOperator::BitXor => As3BinOp::BitXor,
        BinaryOperator::Equal => As3BinOp::EqEq,
        BinaryOperator::StrictEqual => As3BinOp::EqEqEq,
        BinaryOperator::NotEqual => As3BinOp::BangEq,
        BinaryOperator::StrictNotEqual => As3BinOp::BangEqEq,
        BinaryOperator::LessThan => As3BinOp::Lt,
        BinaryOperator::LessThanEqual => As3BinOp::LtEq,
        BinaryOperator::GreaterThan => As3BinOp::Gt,
        BinaryOperator::GreaterThanEqual => As3BinOp::GtEq,
        BinaryOperator::LogicalAnd => As3BinOp::And,
        BinaryOperator::LogicalOr => As3BinOp::Or,
        BinaryOperator::In => As3BinOp::In,
        BinaryOperator::NullCoalesce => As3BinOp::NullCoalesce,
        _ => return None,
    })
}
