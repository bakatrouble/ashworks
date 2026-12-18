// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: exotic property items (split of
//! `convert/expr3.rs`).

use std::rc::Rc;

use crate::flash::abc::avm2::model::apply_type_avm2_item::ApplyTypeAvm2Item;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::get_descendants_avm2_item::GetDescendantsAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr};
use crate::ir::expr::ExprKind;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

fn next_expr(
    ctx: &mut ConvertCtx<'_>,
    value: bool,
    index: &Box<dyn GraphTargetItem>,
    obj: &Box<dyn GraphTargetItem>,
    local_reg: &Option<Box<dyn GraphTargetItem>>,
    line: i32,
) -> ExprRef {
    Expr::at(
        ExprKind::Next {
            value,
            index: convert_expr(ctx, index.as_ref()),
            obj: convert_expr(ctx, obj.as_ref()),
            local_reg: local_reg.as_ref().map(|l| convert_expr(ctx, l.as_ref())),
        },
        line,
    )
}

/// Family dispatch: exotic property items.
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<DeletePropertyAvm2Item>() {
        let target = match &v.property_name {
            Some(prop) => convert_member_like(
                ctx,
                item,
                v.object.as_ref(),
                prop.as_ref(),
                false,
                None,
                None,
            ),
            None => convert_expr(ctx, v.object.as_ref()),
        };
        return Some((
            "DeletePropertyAvm2Item",
            Expr::at(ExprKind::Delete { target }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<ApplyTypeAvm2Item>() {
        let object = convert_expr(ctx, v.object.as_ref());
        let params = v
            .params
            .iter()
            .map(|p| convert_expr(ctx, p.as_ref()))
            .collect();
        return Some((
            "ApplyTypeAvm2Item",
            Expr::at(ExprKind::ApplyType { object, params }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetDescendantsAvm2Item>() {
        let object = convert_expr(ctx, v.object.as_ref());
        let name = match &v.multiname {
            Some(m) => convert_expr(ctx, m.as_ref()),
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
            next_expr(ctx, false, &v.index, &v.obj, &v.local_reg, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<NextValueAvm2Item>() {
        return Some((
            "NextValueAvm2Item",
            next_expr(ctx, true, &v.index, &v.obj, &v.local_reg, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<HasNextAvm2Item>() {
        let obj = v.obj.as_ref().map(|o| convert_expr(ctx, o.as_ref()));
        let index = v.index.as_ref().map(|i| convert_expr(ctx, i.as_ref()));
        return Some((
            "HasNextAvm2Item",
            Expr::at(ExprKind::HasNext { obj, index }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<FilteredCheckAvm2Item>() {
        let object = convert_expr(ctx, v.object.as_ref());
        return Some((
            "FilteredCheckAvm2Item",
            Expr::at(ExprKind::CheckFilter { object }, line),
        ));
    }
    None
}
