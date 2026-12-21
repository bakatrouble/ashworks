// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: unary operations (split of
//! `convert/expr2.rs`).

use crate::flash::abc::avm2::model::operations::bit_not_avm2_item::BitNotAvm2Item;
use crate::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_decrement_avm2_item::PreDecrementAvm2Item;
use crate::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
use crate::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::unary_op::UnaryOp;
use crate::graph::model::unary_op_item::UnaryOpItemBase;

use super::{ConvertCtx, convert_expr, convert_ty_opt};
use crate::ir::expr::ExprKind;
use crate::ir::ops::UnOp;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

macro_rules! unary {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $op:expr, $label:expr) => {
        if let Some(v) = $any.downcast_ref::<$ty>() {
            let operand = v.get_value().map_or_else(
                || Expr::new(ExprKind::Empty),
                |x| convert_expr($ctx, &**crate::graph::unit_arena::must_rc(x)),
            );
            return Some((
                $label,
                Expr::at(
                    ExprKind::Unary {
                        op: $op,
                        operand,
                        ty: None,
                    },
                    $item.get_line(),
                ),
            ));
        }
    };
}

/// Family dispatch: unary operations.
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    unary!(ctx, item, any, NegAvm2Item, UnOp::Neg, "NegAvm2Item");
    unary!(ctx, item, any, UnPlusAvm2Item, UnOp::Plus, "UnPlusAvm2Item");
    unary!(
        ctx,
        item,
        any,
        BitNotAvm2Item,
        UnOp::BitNot,
        "BitNotAvm2Item"
    );
    unary!(
        ctx,
        item,
        any,
        TypeOfAvm2Item,
        UnOp::TypeOf,
        "TypeOfAvm2Item"
    );
    unary!(ctx, item, any, NotItem, UnOp::Not, "NotItem");
    if let Some(v) = any.downcast_ref::<PreIncrementAvm2Item>() {
        let operand = v.get_value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "PreIncrementAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreInc,
                    operand,
                    ty: convert_ty_opt(
                        v.type_item
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<PreDecrementAvm2Item>() {
        let operand = v.get_value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "PreDecrementAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreDec,
                    operand,
                    ty: convert_ty_opt(
                        v.type_item
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<UnaryOpItemBase>() {
        let op = match v.operator.as_str() {
            "-" => UnOp::Neg,
            "+" => UnOp::Plus,
            "!" => UnOp::Not,
            "~" => UnOp::BitNot,
            "typeof " => UnOp::TypeOf,
            "++" => UnOp::PreInc,
            "--" => UnOp::PreDec,
            _ => return None,
        };
        let operand = v.value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "UnaryOpItemBase",
            Expr::at(
                ExprKind::Unary {
                    op,
                    operand,
                    ty: None,
                },
                item.get_line(),
            ),
        ));
    }
    None
}
