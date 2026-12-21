// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: logical/ternary/comma/temp families (split
//! of `convert/expr2.rs`).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::model::ternar_op_item::TernarOpItem;

use super::{ConvertCtx, convert_expr};
use crate::ir::expr::ExprKind;
use crate::ir::ops::BinOp;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

/// Family dispatch: logical/ternary/comma/temp.
#[expect(clippy::too_many_lines, reason = "converter dispatch chain")]
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    if let Some(v) = any.downcast_ref::<AndItem>() {
        return Some((
            "AndItem",
            Expr::at(
                ExprKind::Binary {
                    op: BinOp::And,
                    left: convert_expr(ctx, &**v.get_left_side()),
                    right: convert_expr(ctx, &**v.get_right_side()),
                    coerce_left: None,
                    coerce_right: None,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<OrItem>() {
        return Some((
            "OrItem",
            Expr::at(
                ExprKind::Binary {
                    op: BinOp::Or,
                    left: convert_expr(ctx, &**v.get_left_side()),
                    right: convert_expr(ctx, &**v.get_right_side()),
                    coerce_left: None,
                    coerce_right: None,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<TernarOpItem>() {
        return Some((
            "TernarOpItem",
            Expr::at(
                ExprKind::Conditional {
                    cond: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.expression)),
                    then_: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.on_true)),
                    else_: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.on_false)),
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<CommaExpressionItem>() {
        let items = v
            .commands
            .iter()
            .map(|c| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*c)))
            .collect();
        return Some((
            "CommaExpressionItem",
            Expr::at(ExprKind::Comma(items), item.get_line()),
        ));
    }
    if let Some(v) = any.downcast_ref::<DuplicateItem>() {
        let value = v
            .base()
            .value
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)));
        return Some((
            "DuplicateItem",
            Expr::at(
                ExprKind::Temp {
                    index: v.temp_index,
                    value,
                    dup_src: false,
                    dup: true,
                    set: false,
                    declaration: false,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DuplicateSourceItem>() {
        let value = v
            .base()
            .value
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)));
        return Some((
            "DuplicateSourceItem",
            Expr::at(
                ExprKind::Temp {
                    index: v.temp_index,
                    value,
                    dup_src: true,
                    dup: false,
                    set: false,
                    declaration: false,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<TemporaryItem>() {
        let value = v
            .base()
            .value
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)));
        return Some((
            "TemporaryItem",
            Expr::at(
                ExprKind::Temp {
                    index: v.temp_index,
                    value,
                    dup_src: false,
                    dup: false,
                    set: false,
                    declaration: false,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetTemporaryItem>() {
        let value = v
            .value()
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)));
        return Some((
            "SetTemporaryItem",
            Expr::at(
                ExprKind::Temp {
                    index: v.temp_index,
                    value,
                    dup_src: false,
                    dup: false,
                    set: true,
                    declaration: v.declaration,
                },
                item.get_line(),
            ),
        ));
    }
    None
}
