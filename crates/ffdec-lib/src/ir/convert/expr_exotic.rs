// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: exotic property items (split of
//! `convert/expr3.rs`).

use std::rc::Rc;

use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;
use crate::ir::expr::ObjectPair;

use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr};
use crate::ir::expr::ExprKind;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

fn next_expr(
    ctx: &mut ConvertCtx<'_>,
    value: bool,
    index: &dyn GraphTargetItem,
    obj: &dyn GraphTargetItem,
    local_reg: Option<&dyn GraphTargetItem>,
    line: i32,
) -> ExprRef {
    Expr::at(
        ExprKind::Next {
            value,
            index: convert_expr(ctx, index),
            obj: convert_expr(ctx, obj),
            local_reg: local_reg.map(|l| convert_expr(ctx, l)),
        },
        line,
    )
}

/// Family dispatch: exotic property items.
#[expect(
    clippy::too_many_lines,
    reason = "Java family dispatch kept whole (single algorithm)"
)]
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<DeletePropertyAvm2Item>() {
        let target = match &v.property_name {
            Some(prop) => convert_member_like(
                ctx,
                item,
                &**crate::graph::unit_arena::must_rc(v.object),
                &**crate::graph::unit_arena::must_rc(*prop),
                false,
                None,
                None,
            ),
            None => convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
        };
        return Some((
            "DeletePropertyAvm2Item",
            Expr::at(ExprKind::Delete { target }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<ApplyTypeAvm2Item>() {
        let object = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        let params = v
            .params
            .iter()
            .map(|p| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*p)))
            .collect();
        return Some((
            "ApplyTypeAvm2Item",
            Expr::at(ExprKind::ApplyType { object, params }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetDescendantsAvm2Item>() {
        let object = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        let name = match &v.multiname {
            Some(m) => convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*m)),
            None => Expr::new(ExprKind::NameExpr {
                text: Rc::from(v.name_str.as_deref().unwrap_or("")),
                name: None,
                namespace: None,
            }),
        };
        return Some((
            "GetDescendantsAvm2Item",
            Expr::at(ExprKind::Descendants { object, name }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<NextNameAvm2Item>() {
        return Some((
            "NextNameAvm2Item",
            next_expr(
                ctx,
                false,
                &**crate::graph::unit_arena::must_rc(v.index),
                &**crate::graph::unit_arena::must_rc(v.obj),
                v.local_reg
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<NextValueAvm2Item>() {
        return Some((
            "NextValueAvm2Item",
            next_expr(
                ctx,
                true,
                &**crate::graph::unit_arena::must_rc(v.index),
                &**crate::graph::unit_arena::must_rc(v.obj),
                v.local_reg
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<HasNextAvm2Item>() {
        let obj = v
            .obj
            .as_ref()
            .map(|o| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*o)));
        let index = v
            .index
            .as_ref()
            .map(|i| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*i)));
        return Some((
            "HasNextAvm2Item",
            Expr::at(ExprKind::HasNext { obj, index }, line),
        ));
    }
    if let Some(converted) = convert_exception(ctx, item, line) {
        return Some(converted);
    }
    if let Some(v) = any.downcast_ref::<FilteredCheckAvm2Item>() {
        let object = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        return Some((
            "FilteredCheckAvm2Item",
            Expr::at(ExprKind::CheckFilter { object }, line),
        ));
    }
    None
}

pub(super) fn object_pair(ctx: &mut ConvertCtx<'_>, pair: &NameValuePair) -> ObjectPair {
    let not_coerced =
        crate::graph::item_arena::with_item(pair.name, |item| item.get_not_coerced(pair.name))
            .unwrap_or(pair.name);
    let not_coerced_rc = crate::graph::unit_arena::must_rc(not_coerced);
    let any = not_coerced_rc.as_any();
    let name_paren = any.downcast_ref::<StringAvm2Item>().is_none()
        && any.downcast_ref::<IntegerValueAvm2Item>().is_none()
        && any.downcast_ref::<DoubleValueAvm2Item>().is_none();
    let unwrapped = crate::graph::unit_arena::must_rc(pair.name)
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .filter(|convert| {
            crate::graph::unit_arena::must_rc(convert.type_item)
                .as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|t| t.type_eq(&TypeItem::string()))
        })
        .and_then(crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item::get_value);
    let name = match unwrapped {
        Some(inner) => convert_expr(ctx, &**crate::graph::unit_arena::must_rc(inner)),
        None => convert_expr(ctx, &**crate::graph::unit_arena::must_rc(pair.name)),
    };
    let value = pair.get_value().map_or_else(
        || Expr::new(ExprKind::Empty),
        |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
    );
    ObjectPair {
        name,
        name_paren,
        value,
    }
}

/// `ExceptionAvm2Item` conversion (retained indices feed
/// the final-process exception checks).
fn convert_exception(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    line: i32,
) -> Option<(&'static str, ExprRef)> {
    use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
    let v = item.as_any().downcast_ref::<ExceptionAvm2Item>()?;
    let display = ctx.render_text(item);
    ctx.report.name_captured += 1;
    Some((
        "ExceptionAvm2Item",
        Expr::at(
            ExprKind::Exception {
                variable_name: v.exception.variable_name.cast_signed(),
                type_name: v.exception.type_name.cast_signed(),
                catch_all: v.catch_all,
                display: Rc::from(display.as_str()),
            },
            line,
        ),
    ))
}

/// Records the legacy item's source instruction address
/// for converted local-reg/set-local/has-next items
/// (register-usage keys for the IR final-process
/// segments; Java `src.getAddress()`).
pub(super) fn record_src_addr(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    expr: &ExprRef,
) {
    record_src_addr_to(
        item,
        expr,
        &mut ctx.report.expr_addrs,
        &mut ctx.report.expr_positions,
    );
}

/// Map-target form of `record_src_addr` (step-7 flip:
/// print-time recorded-IR hits record into the stack
/// harvest with the same key rules).
pub(crate) fn record_src_addr_to(
    item: &dyn GraphTargetItem,
    expr: &ExprRef,
    expr_addrs: &mut std::collections::HashMap<usize, i32>,
    expr_positions: &mut std::collections::HashMap<usize, i32>,
) {
    use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
    use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
    use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
    let any = item.as_any();
    let is_as2_key_item = any.downcast_ref::<StoreRegisterActionItem>().is_some()
        || any.downcast_ref::<DirectValueActionItem>().is_some();
    if any.downcast_ref::<LocalRegAvm2Item>().is_none()
        && any.downcast_ref::<SetLocalAvm2Item>().is_none()
        && any.downcast_ref::<HasNextAvm2Item>().is_none()
        && !is_as2_key_item
    {
        return;
    }
    let addr = item
        .base()
        .src
        .as_ref()
        .map_or(-1, |src| i32::try_from(src.get_address()).unwrap_or(-1));
    let ptr = std::rc::Rc::as_ptr(expr).cast::<()>() as usize;
    expr_addrs.insert(ptr, addr);
    if is_as2_key_item {
        expr_positions.insert(ptr, item.get_pos());
    }
}
