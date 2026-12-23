// SPDX-License-Identifier: LGPL-3.0-or-later
//! Late dispatch groups of `convert_family_b`
//! (split of `as2_family_b.rs` for the layout limit).

use ash_ast::as3::ast::UnOp as AshUnOp;

use crate::graph::graph_target_item::GraphTargetItem;

use super::{
    As2PreDecrementActionItem, As2PreIncrementActionItem, ConvResult, ConvertCtx,
    DecrementActionItem, Expr, ExprKind, IncrementActionItem, MBStringLengthActionItem,
    PostDecrementActionItem, PostIncrementActionItem, TernarOpItem, TypeOfActionItem, UnOp,
    UnaryOpItemBase, call_name, convert_expr, int_expr,
};
use crate::graph::ir::ops::BinOp;
use crate::graph::item_arena::ItemId;
use crate::graph::item_enum::GraphItem;

pub(super) fn convert_typeof_and_inc_dec(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.as_item::<TypeOfActionItem>() {
        let operand = convert_expr(ctx, v.base().value_required());
        return Some((
            "TypeOfActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::TypeOf,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<MBStringLengthActionItem>() {
        let operand = convert_expr(ctx, v.base().value_required());
        let wrapped = if matches!(
            &operand.kind,
            ExprKind::Binary { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Conditional { .. }
                | ExprKind::Assign { .. }
                | ExprKind::Comma(_)
        ) {
            Expr::at(ExprKind::Paren(operand), line)
        } else {
            operand
        };
        return Some((
            "MBStringLengthActionItem",
            call_name("mblength", vec![wrapped], line),
        ));
    }
    if let Some(v) = any.as_item::<IncrementActionItem>() {
        return Some((
            "IncrementActionItem",
            Expr::at(
                ExprKind::Binary {
                    op: BinOp::Add,
                    left: convert_expr(ctx, v.object),
                    right: int_expr(1, line),
                    coerce_left: None,
                    coerce_right: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<DecrementActionItem>() {
        return Some((
            "DecrementActionItem",
            Expr::at(
                ExprKind::Binary {
                    op: BinOp::Sub,
                    left: convert_expr(ctx, v.object),
                    right: int_expr(1, line),
                    coerce_left: None,
                    coerce_right: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<PostIncrementActionItem>() {
        return Some((
            "PostIncrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostInc,
                    operand: convert_expr(ctx, v.object),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<PostDecrementActionItem>() {
        return Some((
            "PostDecrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostDec,
                    operand: convert_expr(ctx, v.object),
                    ty: None,
                },
                line,
            ),
        ));
    }
    None
}

pub(super) fn convert_pre_inc_dec_unary(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.as_item::<As2PreIncrementActionItem>() {
        let operand = v
            .unary_base()
            .value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        return Some((
            "PreIncrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreInc,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<As2PreDecrementActionItem>() {
        let operand = v
            .unary_base()
            .value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        return Some((
            "PreDecrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreDec,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<UnaryOpItemBase>() {
        let op = match v.operator {
            AshUnOp::Neg => UnOp::Neg,
            AshUnOp::Plus => UnOp::Plus,
            AshUnOp::Not => UnOp::Not,
            AshUnOp::BitNot => UnOp::BitNot,
            AshUnOp::Typeof => UnOp::TypeOf,
            AshUnOp::PreInc => UnOp::PreInc,
            AshUnOp::PreDec => UnOp::PreDec,
            AshUnOp::PostInc => UnOp::PostInc,
            AshUnOp::PostDec => UnOp::PostDec,
        };
        let operand = v
            .value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        return Some((
            "UnaryOpItemBase",
            Expr::at(
                ExprKind::Unary {
                    op,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<TernarOpItem>() {
        let _ = v;
        return None;
    }
    None
}
