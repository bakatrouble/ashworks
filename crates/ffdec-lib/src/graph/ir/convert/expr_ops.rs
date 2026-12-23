// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: binary/unary operations, ternary/comma,
//! temp/duplicate family, AS2 operations.

use std::rc::Rc;

use ash_ast::as2::ast::BinaryOperator;

use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item as ModelInAvm2Item;
use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item;
use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
use crate::flash::abc::avm2::model::operations::in_avm2_item::InAvm2Item;
use crate::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;
use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;
use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;
use crate::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use crate::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use crate::graph::item_enum::GraphItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;

use super::{ConvertCtx, convert_expr};
use crate::graph::ir::expr::ExprKind;
use crate::graph::ir::ops::BinOp;
use crate::graph::ir::{Expr, ExprRef};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

type ConvResult = Option<(&'static str, ExprRef)>;

fn binary(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
    op: BinOp,
    base: &BinaryOpItemBase,
) -> ExprRef {
    let line = with_item(item_id, GraphItem::get_line).unwrap_or_default();
    Expr::at(
        ExprKind::Binary {
            op,
            left: convert_expr(ctx, base.left_side),
            right: convert_expr(ctx, base.right_side),
            coerce_left: base.coerce_left.clone().map(|s| Rc::from(s.as_str())),
            coerce_right: base.coerce_right.clone().map(|s| Rc::from(s.as_str())),
        },
        line,
    )
}

macro_rules! binop {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $op:expr, $label:expr) => {
        if let Some(v) = $any.as_item::<$ty>() {
            return Some(($label, binary($ctx, $item, $op, v.binary_base())));
        }
    };
}

fn ir_binop(operator: BinaryOperator) -> Option<BinOp> {
    Some(match operator {
        BinaryOperator::Add => BinOp::Add,
        BinaryOperator::Sub => BinOp::Sub,
        BinaryOperator::Multiply => BinOp::Mul,
        BinaryOperator::Divide => BinOp::Div,
        BinaryOperator::Modulo => BinOp::Mod,
        BinaryOperator::BitShiftLeft => BinOp::LShift,
        BinaryOperator::BitShiftRight => BinOp::RShift,
        BinaryOperator::BitShiftRightUnsigned => BinOp::URShift,
        BinaryOperator::BitAnd => BinOp::BitAnd,
        BinaryOperator::BitOr => BinOp::BitOr,
        BinaryOperator::BitXor => BinOp::BitXor,
        BinaryOperator::Equal => BinOp::Eq,
        BinaryOperator::StrictEqual => BinOp::StrictEq,
        BinaryOperator::NotEqual => BinOp::Neq,
        BinaryOperator::StrictNotEqual => BinOp::StrictNeq,
        BinaryOperator::LessThan => BinOp::Lt,
        BinaryOperator::LessThanEqual => BinOp::Le,
        BinaryOperator::GreaterThan => BinOp::Gt,
        BinaryOperator::GreaterThanEqual => BinOp::Ge,
        BinaryOperator::LogicalAnd => BinOp::And,
        BinaryOperator::LogicalOr => BinOp::Or,
        BinaryOperator::NullCoalesce => BinOp::NullCoalesce,
        BinaryOperator::In => BinOp::In,
        BinaryOperator::InstanceOf => BinOp::InstanceOf,
        BinaryOperator::As => BinOp::As,
        BinaryOperator::Is => BinOp::Is,
        _ => return None,
    })
}

/// Family dispatch: operations + temps.
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    binop!(ctx, item_id, any, AddAvm2Item, BinOp::Add, "AddAvm2Item");
    binop!(
        ctx,
        item_id,
        any,
        DivideAvm2Item,
        BinOp::Div,
        "DivideAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        MultiplyAvm2Item,
        BinOp::Mul,
        "MultiplyAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        ModuloAvm2Item,
        BinOp::Mod,
        "ModuloAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        SubtractAvm2Item,
        BinOp::Sub,
        "SubtractAvm2Item"
    );
    convert_integer_and_local_reg(ctx, item_id)
}

/// Family dispatch tail: shifts, bits, comparisons.
pub(super) fn convert_integer_and_local_reg(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
) -> ConvResult {
    let item_rc = must_rc(item_id);
    let any = &*item_rc;
    binop!(
        ctx,
        item_id,
        any,
        LShiftAvm2Item,
        BinOp::LShift,
        "LShiftAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        RShiftAvm2Item,
        BinOp::RShift,
        "RShiftAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        URShiftAvm2Item,
        BinOp::URShift,
        "URShiftAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        BitAndAvm2Item,
        BinOp::BitAnd,
        "BitAndAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        BitOrAvm2Item,
        BinOp::BitOr,
        "BitOrAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        BitXorAvm2Item,
        BinOp::BitXor,
        "BitXorAvm2Item"
    );
    binop!(ctx, item_id, any, EqAvm2Item, BinOp::Eq, "EqAvm2Item");
    binop!(
        ctx,
        item_id,
        any,
        StrictEqAvm2Item,
        BinOp::StrictEq,
        "StrictEqAvm2Item"
    );
    binop!(ctx, item_id, any, NeqAvm2Item, BinOp::Neq, "NeqAvm2Item");
    binop!(
        ctx,
        item_id,
        any,
        StrictNeqAvm2Item,
        BinOp::StrictNeq,
        "StrictNeqAvm2Item"
    );
    binop!(ctx, item_id, any, LtAvm2Item, BinOp::Lt, "LtAvm2Item");
    binop!(ctx, item_id, any, LeAvm2Item, BinOp::Le, "LeAvm2Item");
    binop!(ctx, item_id, any, GtAvm2Item, BinOp::Gt, "GtAvm2Item");
    binop!(ctx, item_id, any, GeAvm2Item, BinOp::Ge, "GeAvm2Item");
    convert_model_in_and_binary(ctx, item_id)
}

/// Family dispatch tail: type ops and fallthroughs.
pub(super) fn convert_model_in_and_binary(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    binop!(
        ctx,
        item_id,
        any,
        AsTypeAvm2Item,
        BinOp::As,
        "AsTypeAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        IsTypeAvm2Item,
        BinOp::Is,
        "IsTypeAvm2Item"
    );
    binop!(
        ctx,
        item_id,
        any,
        InstanceOfAvm2Item,
        BinOp::InstanceOf,
        "InstanceOfAvm2Item"
    );
    binop!(ctx, item_id, any, InAvm2Item, BinOp::In, "InAvm2Item");
    binop!(
        ctx,
        item_id,
        any,
        NullCoalesceAvm2Item,
        BinOp::NullCoalesce,
        "NullCoalesceAvm2Item"
    );
    if let Some(v) = any.as_item::<ModelInAvm2Item>() {
        return Some((
            "InAvm2Item(model)",
            Expr::at(
                ExprKind::Binary {
                    op: BinOp::In,
                    left: convert_expr(ctx, v.object),
                    right: convert_expr(ctx, v.collection),
                    coerce_left: None,
                    coerce_right: None,
                },
                item.get_line(),
            ),
        ));
    }
    if let Some(r) = super::expr_core::convert_family(ctx, item_id) {
        return Some(r);
    }
    if let Some(v) = any.as_item::<BinaryOpItemBase>() {
        if let Some(op) = ir_binop(v.operator) {
            return Some(("BinaryOpItemBase", binary(ctx, item_id, op, v)));
        }
        return None;
    }
    if let Some(r) = super::expr_unary::convert_family(ctx, item_id) {
        return Some(r);
    }
    super::expr_as2::convert_family(ctx, item_id)
}
