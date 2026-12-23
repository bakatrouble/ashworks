// SPDX-License-Identifier: LGPL-3.0-or-later
//! `convert_family` tail branches split from
//! `expr_assign` for the layout limit.

use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::parenthesis_item::ParenthesisItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::type_item::TypeItem;

use super::{ConvertCtx, convert_expr};
use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::graph::ir::expr::ExprKind;
use crate::graph::ir::{Expr, ExprRef};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::item_enum::GraphItem;
use crate::graph::unit_arena::must_rc;

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn convert_construction_items(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    let item_rc = must_rc(item_id);
    let _item = &*item_rc;
    if let Some(v) = any.as_item::<NewArrayAvm2Item>() {
        let values = v.values.iter().map(|x| convert_expr(ctx, *x)).collect();
        return Some((
            "NewArrayAvm2Item",
            Expr::at(ExprKind::ArrayLit(values), line),
        ));
    }
    if let Some(v) = any.as_item::<NewObjectAvm2Item>() {
        let pairs = v
            .pairs
            .iter()
            .map(|pair| {
                let pair_rc = must_rc(*pair);

                let pair = crate::helpers::expect_some(
                    pair_rc.as_item::<NameValuePair>(),
                    "pairs hold NameValuePair items",
                );
                super::expr_exotic::object_pair(ctx, pair)
            })
            .collect();
        return Some((
            "NewObjectAvm2Item",
            Expr::at(ExprKind::ObjectLit(pairs), line),
        ));
    }
    if any.as_item::<SwapItem>().is_some() {
        return Some(("SwapItem", Expr::at(ExprKind::Swap, line)));
    }
    if let Some(v) = any.as_item::<PushItem>() {
        if v.as_comment {
            if let Some(inner_id) = v.value() {
                let converted = convert_expr(ctx, inner_id);
                return Some(("PushItem", converted));
            }
            return Some(("PushItem", Expr::at(ExprKind::Empty, line)));
        }
        return None;
    }
    if let Some(v) = any.as_item::<PopItem>() {
        let resolved = v.resolved_value.map(|x| convert_expr(ctx, x));
        return Some(("PopItem", Expr::at(ExprKind::Pop(resolved, v.order), line)));
    }
    if let Some(v) = any.as_item::<IncrementAvm2Item>() {
        return Some((
            "IncrementAvm2Item",
            inc_amt(ctx, v.get_value(), true, v.is_integer(), line),
        ));
    }
    if let Some(v) = any.as_item::<DecrementAvm2Item>() {
        return Some((
            "DecrementAvm2Item",
            inc_amt(ctx, v.get_value(), false, v.is_integer(), line),
        ));
    }
    if any.as_item::<DefaultItem>().is_some() {
        return Some(("DefaultItem", Expr::at(ExprKind::Default, line)));
    }
    if any.as_item::<EmptyCommand>().is_some() {
        return Some(("EmptyCommand", Expr::at(ExprKind::Empty, line)));
    }
    if let Some(v) = any.as_item::<ParenthesisItem>() {
        let converted = v
            .base()
            .value
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        return Some((
            "ParenthesisItem",
            Expr::at(ExprKind::Paren(converted), line),
        ));
    }
    super::expr_exotic::convert_family(ctx, item_id)
}

fn inc_amt(
    ctx: &mut ConvertCtx<'_>,
    value: Option<ItemId>,
    increment: bool,
    integer: bool,
    line: i32,
) -> ExprRef {
    let value_is_int = value.is_some_and(|__value_id| {
        with_item(__value_id, |x| {
            must_rc(x.return_type(__value_id))
                .as_item::<TypeItem>()
                .is_some_and(|t| t.type_eq(&TypeItem::int()))
        })
        .unwrap_or(false)
    });
    let converted = value.map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
    Expr::at(
        ExprKind::IncAmt {
            value: converted,
            increment,
            integer,
            value_is_int,
        },
        line,
    )
}
