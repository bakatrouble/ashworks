// SPDX-License-Identifier: LGPL-3.0-or-later
//! `convert_family` tail branches split from
//! `expr3` for the layout limit.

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
use crate::graph::unit_arena::must_rc;

use super::{ConvertCtx, convert_expr};
use crate::ir::expr::ExprKind;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn convert_family_tail(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    any: &dyn std::any::Any,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.downcast_ref::<NewArrayAvm2Item>() {
        let values = v
            .values
            .iter()
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*x)))
            .collect();
        return Some((
            "NewArrayAvm2Item",
            Expr::at(ExprKind::ArrayLit(values), line),
        ));
    }
    if let Some(v) = any.downcast_ref::<NewObjectAvm2Item>() {
        let pairs = v
            .pairs
            .iter()
            .map(|pair| {
                let pair_rc = crate::graph::unit_arena::must_rc(*pair);
                #[expect(
                    clippy::expect_used,
                    reason = "pairs hold NameValuePair items by construction"
                )]
                let pair = pair_rc
                    .as_any()
                    .downcast_ref::<crate::flash::abc::avm2::model::name_value_pair::NameValuePair>(
                    )
                    .expect("pairs hold NameValuePair items");
                super::expr_exotic::object_pair(ctx, pair)
            })
            .collect();
        return Some((
            "NewObjectAvm2Item",
            Expr::at(ExprKind::ObjectLit(pairs), line),
        ));
    }
    if any.downcast_ref::<SwapItem>().is_some() {
        return Some(("SwapItem", Expr::at(ExprKind::Swap, line)));
    }
    if let Some(v) = any.downcast_ref::<PushItem>() {
        if v.as_comment {
            if let Some(inner) = v.value().and_then(crate::graph::item_arena::item_rc) {
                let converted = convert_expr(ctx, &**inner);
                return Some(("PushItem", converted));
            }
            return Some(("PushItem", Expr::at(ExprKind::Empty, line)));
        }
        return None;
    }
    if let Some(v) = any.downcast_ref::<PopItem>() {
        let resolved = v.resolved_value.map(|x| convert_expr(ctx, &**must_rc(x)));
        return Some(("PopItem", Expr::at(ExprKind::Pop(resolved, v.order), line)));
    }
    if let Some(v) = any.downcast_ref::<IncrementAvm2Item>() {
        return Some((
            "IncrementAvm2Item",
            inc_amt(ctx, v.get_value(), true, v.is_integer(), line),
        ));
    }
    if let Some(v) = any.downcast_ref::<DecrementAvm2Item>() {
        return Some((
            "DecrementAvm2Item",
            inc_amt(ctx, v.get_value(), false, v.is_integer(), line),
        ));
    }
    if any.downcast_ref::<DefaultItem>().is_some() {
        return Some(("DefaultItem", Expr::at(ExprKind::Default, line)));
    }
    if any.downcast_ref::<EmptyCommand>().is_some() {
        return Some(("EmptyCommand", Expr::at(ExprKind::Empty, line)));
    }
    if let Some(v) = any.downcast_ref::<ParenthesisItem>() {
        let converted = v.base().value.map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**must_rc(x)),
        );
        return Some((
            "ParenthesisItem",
            Expr::at(ExprKind::Paren(converted), line),
        ));
    }
    super::expr_exotic::convert_family(ctx, item)
}

fn inc_amt(
    ctx: &mut ConvertCtx<'_>,
    value: Option<crate::graph::item_arena::ItemId>,
    increment: bool,
    integer: bool,
    line: i32,
) -> ExprRef {
    let value_is_int = value.is_some_and(|__value_id| {
        crate::graph::item_arena::with_item(__value_id, |x| {
            crate::graph::unit_arena::must_rc(x.return_type())
                .as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|t| t.type_eq(&TypeItem::int()))
        })
        .unwrap_or(false)
    });
    let converted = value.map_or_else(
        || Expr::new(ExprKind::Empty),
        |x| convert_expr(ctx, &**must_rc(x)),
    );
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
