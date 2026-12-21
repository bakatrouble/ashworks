// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: call/construct/super families (split of
//! `convert/expr.rs`).

use std::rc::Rc;

use crate::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use crate::flash::abc::avm2::model::call_method_avm2_item::CallMethodAvm2Item;
use crate::flash::abc::avm2::model::call_static_avm2_item::CallStaticAvm2Item;
use crate::flash::abc::avm2::model::call_super_avm2_item::CallSuperAvm2Item;
use crate::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use crate::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use crate::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use crate::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::get_super_avm2_item::GetSuperAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::set_super_avm2_item::SetSuperAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;

use super::expr::{lit, super_prefix, try_getdef};
use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr, convert_ty_opt, opaque};
use crate::ir::expr::ExprKind;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

/// Family dispatch: calls/constructs/super.
#[expect(clippy::too_many_lines, reason = "converter dispatch chain")]
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    if let Some(v) = any.downcast_ref::<CallAvm2Item>() {
        let callee = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.function));
        let receiver = Some(convert_expr(
            ctx,
            &**crate::graph::unit_arena::must_rc(v.receiver),
        ));
        let args = v
            .arguments
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "CallAvm2Item",
            lit(
                ExprKind::Call {
                    callee,
                    args,
                    receiver,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallMethodAvm2Item>() {
        let receiver = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.receiver));
        let args = v
            .arguments
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "CallMethodAvm2Item",
            lit(
                ExprKind::CallMethod {
                    receiver,
                    method: Rc::from(v.method_name.as_str()),
                    args,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallStaticAvm2Item>() {
        let receiver = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.receiver));
        let args = v
            .arguments
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "CallStaticAvm2Item",
            lit(
                ExprKind::CallMethod {
                    receiver,
                    method: Rc::from(v.method_name.as_str()),
                    args,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<ConstructAvm2Item>() {
        let callee = match crate::graph::item_arena::with_item(v.object, |item| {
            item.as_any()
                .downcast_ref::<GetPropertyAvm2Item>()
                .and_then(|gp| {
                    crate::graph::item_arena::with_item(gp.property_name, |pn| {
                        pn.as_any().downcast_ref::<FullMultinameAvm2Item>().cloned()
                    })
                    .unwrap_or_default()
                })
        })
        .unwrap_or_default()
        {
            Some(fm) => try_getdef(ctx, &fm).unwrap_or_else(|| {
                convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object))
            }),
            None => convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
        };
        let args = v
            .args
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "ConstructAvm2Item",
            lit(ExprKind::New { callee, args }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<ConstructPropAvm2Item>() {
        let callee = match crate::graph::unit_arena::must_rc(v.property_name)
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
        {
            Some(fm) => try_getdef(ctx, fm).unwrap_or_else(|| {
                convert_member_like(
                    ctx,
                    item,
                    &**crate::graph::unit_arena::must_rc(v.object),
                    &**crate::graph::unit_arena::must_rc(v.property_name),
                    false,
                    v.type_item
                        .and_then(crate::graph::item_arena::item_rc)
                        .as_ref()
                        .map(|rc| &***rc),
                    None,
                )
            }),
            None => convert_member_like(
                ctx,
                item,
                &**crate::graph::unit_arena::must_rc(v.object),
                &**crate::graph::unit_arena::must_rc(v.property_name),
                false,
                v.type_item
                    .and_then(crate::graph::item_arena::item_rc)
                    .as_ref()
                    .map(|rc| &***rc),
                None,
            ),
        };
        let args = v
            .args
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "ConstructPropAvm2Item",
            lit(ExprKind::New { callee, args }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallSuperAvm2Item>() {
        let prefix = super_prefix(ctx, &**crate::graph::unit_arena::must_rc(v.receiver));
        let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.multiname));
        let args = v
            .arguments
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "CallSuperAvm2Item",
            lit(ExprKind::SuperCall { prefix, name, args }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetSuperAvm2Item>() {
        let prefix = super_prefix(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.property_name));
        return Some((
            "GetSuperAvm2Item",
            lit(ExprKind::SuperMember { prefix, name }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<ConstructSuperAvm2Item>() {
        let prefix = if crate::flash::abc::avm2::model::avm2_item::render_item_empty(
            &**crate::graph::unit_arena::must_rc(v.object),
        ) == "this"
        {
            None
        } else {
            Some(convert_expr(
                ctx,
                &**crate::graph::unit_arena::must_rc(v.object),
            ))
        };
        let args = v
            .args
            .iter()
            .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
            .collect();
        return Some((
            "ConstructSuperAvm2Item",
            lit(ExprKind::SuperConstruct { prefix, args }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetSuperAvm2Item>() {
        let prefix = super_prefix(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.property_name));
        let target = Expr::new(ExprKind::SuperMember { prefix, name });
        let value = v
            .get_value()
            .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)));
        let compound = v.compound_operator.clone().map(|s| Rc::from(s.as_str()));
        let converted_value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*x)))
        } else {
            value
        };
        return Some((
            "SetSuperAvm2Item",
            lit(
                ExprKind::Assign {
                    target,
                    value: converted_value,
                    compound,
                    ty: convert_ty_opt(
                        v.type_item
                            .and_then(crate::graph::item_arena::item_rc)
                            .as_ref()
                            .map(|rc| &***rc),
                    ),
                    declared_ty: None,
                    init_property: false,
                },
                item,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<FindPropertyAvm2Item>() {
        let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.property_name));
        return Some((
            "FindPropertyAvm2Item",
            lit(ExprKind::FindProperty { name }, item),
        ));
    }
    if let Some(v) = any.downcast_ref::<FullMultinameAvm2Item>() {
        let text = ctx.render_text(item);
        ctx.report.name_captured += 1;
        let name = v
            .name
            .as_ref()
            .map(|n| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*n)));
        let namespace = v
            .namespace
            .as_ref()
            .map(|n| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*n)));
        return Some((
            "FullMultinameAvm2Item",
            lit(
                ExprKind::NameExpr {
                    text: Rc::from(text.as_str()),
                    name,
                    namespace,
                },
                item,
            ),
        ));
    }
    if any.downcast_ref::<FindDefAvm2Item>().is_some() {
        let converted = opaque(ctx, item, "FindDefAvm2Item");
        return Some(("FindDefAvm2Item", converted));
    }
    if let Some(v) = any.downcast_ref::<NewFunctionAvm2Item>() {
        let display = ctx.render_text(item);
        ctx.report.name_captured += 1;
        return Some((
            "NewFunctionAvm2Item",
            lit(
                ExprKind::FunctionRef {
                    display: Rc::from(display.as_str()),
                    name: Rc::from(v.function_name.as_str()),
                    method_index: v.method_index,
                    script_index: v.script_index,
                    class_index: v.class_index,
                    is_static: v.is_static,
                    path: Rc::from(v.path.as_str()),
                },
                item,
            ),
        ));
    }
    None
}
