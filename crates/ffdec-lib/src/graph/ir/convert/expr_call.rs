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

use super::expr::{lit, super_prefix, try_getdef};
use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr, convert_ty_opt, opaque};
use crate::flash::abc::avm2::model::avm2_item::render_item_empty;
use crate::graph::ir::expr::ExprKind;
use crate::graph::ir::{Expr, ExprRef};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

type ConvResult = Option<(&'static str, ExprRef)>;

/// Family dispatch: calls/constructs/super.
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    if let Some(v) = any.as_item::<CallAvm2Item>() {
        let callee = convert_expr(ctx, v.function);
        let receiver = Some(convert_expr(ctx, v.receiver));
        let args = v.arguments.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "CallAvm2Item",
            lit(
                ExprKind::Call {
                    callee,
                    args,
                    receiver,
                },
                item_id,
            ),
        ));
    }
    if let Some(v) = any.as_item::<CallMethodAvm2Item>() {
        let receiver = convert_expr(ctx, v.receiver);
        let args = v.arguments.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "CallMethodAvm2Item",
            lit(
                ExprKind::CallMethod {
                    receiver,
                    method: Rc::from(v.method_name.as_str()),
                    args,
                },
                item_id,
            ),
        ));
    }
    if let Some(v) = any.as_item::<CallStaticAvm2Item>() {
        let receiver = convert_expr(ctx, v.receiver);
        let args = v.arguments.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "CallStaticAvm2Item",
            lit(
                ExprKind::CallMethod {
                    receiver,
                    method: Rc::from(v.method_name.as_str()),
                    args,
                },
                item_id,
            ),
        ));
    }
    if let Some(v) = any.as_item::<ConstructAvm2Item>() {
        let callee = match with_item(v.object, |item| {
            item.as_item::<GetPropertyAvm2Item>().and_then(|gp| {
                with_item(gp.property_name, |pn| {
                    pn.as_item::<FullMultinameAvm2Item>()
                        .map(FullMultinameAvm2Item::arena_copy)
                })
                .unwrap_or_default()
            })
        })
        .unwrap_or_default()
        {
            Some(fm) => try_getdef(ctx, &fm).unwrap_or_else(|| convert_expr(ctx, v.object)),
            None => convert_expr(ctx, v.object),
        };
        let args = v.args.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "ConstructAvm2Item",
            lit(ExprKind::New { callee, args }, item_id),
        ));
    }
    convert_integer_and_local_reg(ctx, item_id)
}

/// Second downcast chain of [`convert_family`].
fn convert_integer_and_local_reg(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    if let Some(v) = any.as_item::<ConstructPropAvm2Item>() {
        let callee = match must_rc(v.property_name).as_item::<FullMultinameAvm2Item>() {
            Some(fm) => try_getdef(ctx, fm).unwrap_or_else(|| {
                convert_member_like(
                    ctx,
                    item_id,
                    v.object,
                    v.property_name,
                    false,
                    v.type_item,
                    None,
                )
            }),
            None => convert_member_like(
                ctx,
                item_id,
                v.object,
                v.property_name,
                false,
                v.type_item,
                None,
            ),
        };
        let args = v.args.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "ConstructPropAvm2Item",
            lit(ExprKind::New { callee, args }, item_id),
        ));
    }
    if let Some(v) = any.as_item::<CallSuperAvm2Item>() {
        let prefix = super_prefix(ctx, v.receiver);
        let name = convert_expr(ctx, v.multiname);
        let args = v.arguments.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "CallSuperAvm2Item",
            lit(ExprKind::SuperCall { prefix, name, args }, item_id),
        ));
    }
    if let Some(v) = any.as_item::<GetSuperAvm2Item>() {
        let prefix = super_prefix(ctx, v.object);
        let name = convert_expr(ctx, v.property_name);
        return Some((
            "GetSuperAvm2Item",
            lit(ExprKind::SuperMember { prefix, name }, item_id),
        ));
    }
    if let Some(v) = any.as_item::<ConstructSuperAvm2Item>() {
        let prefix = if render_item_empty(v.object) == "this" {
            None
        } else {
            Some(convert_expr(ctx, v.object))
        };
        let args = v.args.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "ConstructSuperAvm2Item",
            lit(ExprKind::SuperConstruct { prefix, args }, item_id),
        ));
    }
    if let Some(v) = any.as_item::<SetSuperAvm2Item>() {
        let prefix = super_prefix(ctx, v.object);
        let name = convert_expr(ctx, v.property_name);
        let target = Expr::new(ExprKind::SuperMember { prefix, name });
        let value = v.get_value().map(|x| convert_expr(ctx, x));
        let compound = v.compound_operator.map(|s| Rc::from(s.text()));
        let converted_value = if v.compound_operator.is_some() {
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x))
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
                    ty: convert_ty_opt(v.type_item),
                    declared_ty: None,
                    init_property: false,
                },
                item_id,
            ),
        ));
    }
    convert_find_property_and_new_function(ctx, item_id)
}

/// Third downcast chain of [`convert_family`].
fn convert_find_property_and_new_function(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    if let Some(v) = any.as_item::<FindPropertyAvm2Item>() {
        let name = convert_expr(ctx, v.property_name);
        return Some((
            "FindPropertyAvm2Item",
            lit(ExprKind::FindProperty { name }, item_id),
        ));
    }
    if let Some(v) = any.as_item::<FullMultinameAvm2Item>() {
        let text = ctx.render_item(item_id);
        ctx.report.name_captured += 1;
        let name = v.name.as_ref().map(|n| convert_expr(ctx, *n));
        let namespace = v.namespace.as_ref().map(|n| convert_expr(ctx, *n));
        return Some((
            "FullMultinameAvm2Item",
            lit(
                ExprKind::NameExpr {
                    text: Rc::from(text.as_str()),
                    name,
                    namespace,
                },
                item_id,
            ),
        ));
    }
    if any.as_item::<FindDefAvm2Item>().is_some() {
        let converted = opaque(ctx, item_id, "FindDefAvm2Item");
        return Some(("FindDefAvm2Item", converted));
    }
    if let Some(v) = any.as_item::<NewFunctionAvm2Item>() {
        let display = ctx.render_item(item_id);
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
                item_id,
            ),
        ));
    }
    None
}
