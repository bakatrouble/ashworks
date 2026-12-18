// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: assignments/coerce/objects/AS2 (FLEX-275 S2).
use std::rc::Rc;

use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::increment_avm2_item::IncrementAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::post_decrement_avm2_item::PostDecrementAvm2Item;
use crate::flash::abc::avm2::model::post_increment_avm2_item::PostIncrementAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::default_item::DefaultItem;
use crate::graph::model::empty_command::EmptyCommand;
use crate::graph::model::parenthesis_item::ParenthesisItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::swap_item::SwapItem;
use crate::graph::type_item::TypeItem;

use super::member::convert_member_like;
use super::{ConvertCtx, convert_expr, convert_ty, convert_ty_opt};
use crate::ir::expr::{ExprKind, ObjectPair};
use crate::ir::ops::UnOp;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<SetLocalAvm2Item>() {
        let value = v.get_value().map(|x| convert_expr(ctx, x));
        let compound_value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, x.as_ref()))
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
                    ty: convert_ty_opt(v.type_item.as_ref()),
                    hide_value: v.hide_value,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetPropertyAvm2Item>() {
        let target = convert_member_like(
            ctx,
            item,
            v.object.as_ref(),
            v.property_name.as_ref(),
            false,
            v.type_item.as_ref(),
            v.call_type.as_ref(),
        );
        let value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, x.as_ref()))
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
                    ty: convert_ty_opt(v.type_item.as_ref()),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<InitPropertyAvm2Item>() {
        let target = convert_member_like(
            ctx,
            item,
            v.object.as_ref(),
            v.property_name.as_ref(),
            false,
            v.type_item.as_ref(),
            None,
        );
        let value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, x.as_ref()))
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
                    ty: convert_ty_opt(v.type_item.as_ref()),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetSlotAvm2Item>() {
        let scope = Some(convert_expr(ctx, v.scope.as_ref()));
        let target = Expr::new(ExprKind::Slot {
            display: Rc::from(v.get_name_as_str(ctx.ld).as_str()),
            scope,
            ty: None,
        });
        ctx.report.name_captured += 1;
        let value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, x.as_ref()))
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
                    ty: convert_ty_opt(v.type_item.as_ref()),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallPropertyAvm2Item>() {
        // CallPropertyAvm2Item.returnType is its type_item
        // (call_property_avm2_item.rs), which Call return
        // queries read as the callee's call_type.
        let callee = convert_member_like(
            ctx,
            item,
            v.receiver.as_ref(),
            v.property_name.as_ref(),
            false,
            v.type_item.as_ref(),
            v.type_item.as_ref(),
        );
        let args = v
            .arguments
            .iter()
            .map(|a| convert_expr(ctx, a.as_ref()))
            .collect();
        return Some((
            "CallPropertyAvm2Item",
            Expr::at(ExprKind::Call { callee, args }, line),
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
                        ty: convert_ty_opt(v.type_item.as_ref()),
                    }),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DecLocalAvm2Item>() {
        return Some((
            "DecLocalAvm2Item",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostDec,
                    operand: Expr::new(ExprKind::Local {
                        reg: v.reg_index,
                        computed: None,
                        ty: convert_ty_opt(v.type_item.as_ref()),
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
                    operand: convert_expr(ctx, v.object.as_ref()),
                    ty: convert_ty_opt(v.type_item.as_ref()),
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
                    operand: convert_expr(ctx, v.object.as_ref()),
                    ty: convert_ty_opt(v.type_item.as_ref()),
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<ConvertAvm2Item>() {
        let value = v
            .get_value()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        let ty = convert_ty(v.type_item.as_ref()).unwrap_or_else(|| crate::ir::TypeExpr::new("*"));
        return Some((
            "ConvertAvm2Item",
            Expr::at(ExprKind::Convert { value, ty }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<CoerceAvm2Item>() {
        let inner = v.get_value();
        let value = inner.map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        let ty = convert_ty(v.type_obj.as_ref()).unwrap_or_else(|| crate::ir::TypeExpr::new("*"));
        let display_downcast = inner.is_some_and(|x| {
            let ret = x.return_type();
            crate::flash::abc::avm2::model::coerce_avm2_item::downcast::is_downcast(
                ctx.ld.abc_index.as_deref(),
                x,
                ret.as_ref(),
                v.type_obj.as_ref(),
                ctx.ld.abc.as_ref(),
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
    if let Some(v) = any.downcast_ref::<NewArrayAvm2Item>() {
        let values = v
            .values
            .iter()
            .map(|x| convert_expr(ctx, x.as_ref()))
            .collect();
        return Some((
            "NewArrayAvm2Item",
            Expr::at(ExprKind::ArrayLit(values), line),
        ));
    }
    if let Some(v) = any.downcast_ref::<NewObjectAvm2Item>() {
        let pairs = v.pairs.iter().map(|pair| object_pair(ctx, pair)).collect();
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
            if let Some(inner) = v.value() {
                let converted = convert_expr(ctx, inner);
                return Some(("PushItem", converted));
            }
            return Some(("PushItem", Expr::at(ExprKind::Empty, line)));
        }
        return None;
    }
    if let Some(v) = any.downcast_ref::<PopItem>() {
        let resolved = v
            .resolved_value
            .as_ref()
            .map(|x| convert_expr(ctx, x.as_ref()));
        return Some(("PopItem", Expr::at(ExprKind::Pop(resolved), line)));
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
        let converted = v
            .base()
            .value
            .as_deref()
            .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
        return Some((
            "ParenthesisItem",
            Expr::at(ExprKind::Paren(converted), line),
        ));
    }
    super::expr_exotic::convert_family(ctx, item)
}

fn inc_amt(
    ctx: &mut ConvertCtx<'_>,
    value: Option<&dyn GraphTargetItem>,
    increment: bool,
    integer: bool,
    line: i32,
) -> ExprRef {
    let value_is_int = value.is_some_and(|x| {
        let ret = x.return_type();
        ret.as_any()
            .downcast_ref::<TypeItem>()
            .is_some_and(|t| t.type_eq(&TypeItem::int()))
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

fn object_pair(ctx: &mut ConvertCtx<'_>, pair: &NameValuePair) -> ObjectPair {
    let not_coerced = pair.name.get_not_coerced();
    let any = not_coerced.as_any();
    let name_paren = any.downcast_ref::<StringAvm2Item>().is_none()
        && any.downcast_ref::<IntegerValueAvm2Item>().is_none()
        && any.downcast_ref::<DoubleValueAvm2Item>().is_none();
    let unwrapped = pair
        .name
        .as_any()
        .downcast_ref::<ConvertAvm2Item>()
        .filter(|convert| {
            convert
                .type_item
                .as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|t| t.type_eq(&TypeItem::string()))
        })
        .and_then(|convert| convert.get_value());
    let name = match unwrapped {
        Some(inner) => convert_expr(ctx, inner),
        None => convert_expr(ctx, pair.name.as_ref()),
    };
    let value = pair
        .get_value()
        .map_or_else(|| Expr::new(ExprKind::Empty), |x| convert_expr(ctx, x));
    ObjectPair {
        name,
        name_paren,
        value,
    }
}
