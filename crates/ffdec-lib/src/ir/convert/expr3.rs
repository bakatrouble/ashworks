// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: assignments/coerce/objects/AS2.
use std::rc::Rc;

use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;

use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr, convert_ty, convert_ty_opt};
use crate::flash::abc::avm2::model::coerce_avm2_item::downcast::is_downcast;
use crate::graph::item_arena::ItemId;
use crate::graph::unit_arena::must_rc;
use crate::ir::expr::ExprKind;
use crate::ir::ops::UnOp;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &**item_rc;
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<SetLocalAvm2Item>() {
        let value = v.get_value().map(|x| convert_expr(ctx, x));
        let compound_value = if v.compound_operator.is_some() {
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x))
        } else {
            None
        };
        return Some((
            "SetLocalAvm2Item",
            Expr::at(
                ExprKind::AssignLocal {
                    reg: v.reg_index,
                    value,
                    compound_op: v.compound_operator.clone().map(|s| Rc::from(s.as_str())),
                    compound_value,
                    ty: convert_ty_opt(v.type_item),
                    hide_value: v.hide_value,
                    declared_ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetPropertyAvm2Item>() {
        let target = convert_member_like(
            ctx,
            item_id,
            v.object,
            v.property_name,
            false,
            v.type_item,
            v.call_type,
        );
        let value = if v.compound_operator.is_some() {
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x))
        } else {
            v.get_value().map(|x| convert_expr(ctx, x))
        };
        return Some((
            "SetPropertyAvm2Item",
            Expr::at(
                ExprKind::Assign {
                    target,
                    value,
                    compound: v.compound_operator.clone().map(|s| Rc::from(s.as_str())),
                    ty: convert_ty_opt(v.type_item),
                    declared_ty: None,
                    init_property: false,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<InitPropertyAvm2Item>() {
        let target = convert_member_like(
            ctx,
            item_id,
            v.object,
            v.property_name,
            false,
            v.type_item,
            None,
        );
        let value = if v.compound_operator.is_some() {
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x))
        } else {
            v.get_value().map(|x| convert_expr(ctx, x))
        };
        return Some((
            "InitPropertyAvm2Item",
            Expr::at(
                ExprKind::Assign {
                    target,
                    value,
                    compound: v.compound_operator.clone().map(|s| Rc::from(s.as_str())),
                    ty: convert_ty_opt(v.type_item),
                    declared_ty: None,
                    init_property: true,
                },
                line,
            ),
        ));
    }
    convert_family_rest(ctx, item_id)
}

/// Second downcast chain of [`convert_family`].
fn convert_family_rest(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &**item_rc;
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<SetSlotAvm2Item>() {
        let scope = Some(convert_expr(ctx, v.scope));
        let target = Expr::new(ExprKind::Slot {
            display: Rc::from(v.get_name_as_str(ctx.ld()).as_str()),
            slot_index: v.slot_index,
            slot_name_index: v.slot_name_index.unwrap_or(-1),
            scope,
            slot_object: Some(convert_expr(ctx, v.slot_object)),
            ty: None,
            declared_ty: None,
        });
        ctx.report.name_captured += 1;
        let value = if v.compound_operator.is_some() {
            v.compound_value.as_ref().map(|x| convert_expr(ctx, *x))
        } else {
            v.get_value().map(|x| convert_expr(ctx, x))
        };
        return Some((
            "SetSlotAvm2Item",
            Expr::at(
                ExprKind::Assign {
                    target,
                    value,
                    compound: v.compound_operator.clone().map(|s| Rc::from(s.as_str())),
                    ty: convert_ty_opt(v.type_item),
                    declared_ty: None,
                    init_property: false,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallPropertyAvm2Item>() {
        // CallProperty returnType is its type_item.
        let callee = convert_member_like(
            ctx,
            item_id,
            v.receiver,
            v.property_name,
            false,
            v.type_item,
            v.type_item,
        );
        let args = v.arguments.iter().map(|a| convert_expr(ctx, *a)).collect();
        return Some((
            "CallPropertyAvm2Item",
            Expr::at(
                ExprKind::Call {
                    callee,
                    args,
                    receiver: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<IncLocalAvm2Item>() {
        return Some((
            "IncLocalAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostInc,
                    operand: Expr::new(ExprKind::Local {
                        reg: v.reg_index,
                        computed: None,
                        ty: convert_ty_opt(v.type_item),
                        declared_ty: None,
                    }),
                    ty: None,
                },
                line,
            ),
        ));
    }
    convert_family_tail(ctx, item_id)
}

/// Third downcast chain of [`convert_family`].
fn convert_family_tail(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &**item_rc;
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<DecLocalAvm2Item>() {
        return Some((
            "DecLocalAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostDec,
                    operand: Expr::new(ExprKind::Local {
                        reg: v.reg_index,
                        computed: None,
                        ty: convert_ty_opt(v.type_item),
                        declared_ty: None,
                    }),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<PostIncrementAvm2Item>() {
        return Some((
            "PostIncrementAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostInc,
                    operand: convert_expr(ctx, v.object),
                    ty: convert_ty_opt(v.type_item),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<PostDecrementAvm2Item>() {
        return Some((
            "PostDecrementAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostDec,
                    operand: convert_expr(ctx, v.object),
                    ty: convert_ty_opt(v.type_item),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<ConvertAvm2Item>() {
        let value = v
            .get_value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        let ty = convert_ty(v.type_item).unwrap_or_else(|| crate::ir::TypeExpr::new("*"));
        return Some((
            "ConvertAvm2Item",
            Expr::at(ExprKind::Convert { value, ty }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<CoerceAvm2Item>() {
        let value = v
            .get_value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |id| convert_expr(ctx, id));
        let ty = convert_ty(v.type_obj).unwrap_or_else(|| crate::ir::TypeExpr::new("*"));
        let display_downcast = v.get_value().is_some_and(|vid| {
            let ret = must_rc(vid).return_type(vid);
            is_downcast(
                ctx.ld().abc_index.as_deref(),
                vid,
                ret,
                v.type_obj,
                ctx.ld().abc.as_ref(),
            )
        });
        return Some((
            "CoerceAvm2Item",
            Expr::at(
                ExprKind::Coerce {
                    value,
                    ty,
                    display_downcast,
                },
                line,
            ),
        ));
    }
    super::expr3_tail::convert_family_tail(ctx, item_id, any, line)
}
