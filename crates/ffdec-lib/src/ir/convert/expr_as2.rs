// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: AS2 operations + variables (split of
//! `convert/expr2.rs`/`expr3.rs`).

use std::rc::Rc;

use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;

use super::{ConvertCtx, convert_expr};
use crate::ir::expr::{ExprKind, Lit};
use crate::ir::ops::BinOp;
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

fn binary_as2(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    op: BinOp,
    base: &BinaryOpItemBase,
) -> ExprRef {
    Expr::at(
        ExprKind::Binary {
            op,
            left: convert_expr(ctx, base.left_side.as_ref()),
            right: convert_expr(ctx, base.right_side.as_ref()),
            coerce_left: base.coerce_left.clone().map(|s| Rc::from(s.as_str())),
            coerce_right: base.coerce_right.clone().map(|s| Rc::from(s.as_str())),
        },
        item.get_line(),
    )
}

macro_rules! binop_as2 {
    ($ctx:expr, $item:expr, $any:expr, $ty:ty, $op:expr, $label:expr) => {
        if let Some(v) = $any.downcast_ref::<$ty>() {
            return Some(($label, binary_as2($ctx, $item, $op, v.binary_base())));
        }
    };
}

/// Family dispatch: AS2 operations/variables.
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    // AS2 binary operations (operations/mod.rs re-exports).
    use crate::flash::action::model::operations::{
        AddActionItem, AndActionItem, BitAndActionItem, BitOrActionItem, BitXorActionItem,
        DivideActionItem, EqActionItem, GeActionItem, GtActionItem, InActionItem,
        InstanceOfActionItem, LeActionItem, LtActionItem, ModuloActionItem, MultiplyActionItem,
        NeqActionItem, OrActionItem, StrictEqActionItem, StrictNeqActionItem, StringAddActionItem,
        SubtractActionItem,
    };
    binop_as2!(ctx, item, any, AddActionItem, BinOp::Add, "AddActionItem");
    binop_as2!(
        ctx,
        item,
        any,
        SubtractActionItem,
        BinOp::Sub,
        "SubtractActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        StringAddActionItem,
        BinOp::StringAdd,
        "StringAddActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        MultiplyActionItem,
        BinOp::Mul,
        "MultiplyActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        DivideActionItem,
        BinOp::Div,
        "DivideActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        ModuloActionItem,
        BinOp::Mod,
        "ModuloActionItem"
    );
    binop_as2!(ctx, item, any, AndActionItem, BinOp::And, "AndActionItem");
    binop_as2!(ctx, item, any, OrActionItem, BinOp::Or, "OrActionItem");
    binop_as2!(
        ctx,
        item,
        any,
        BitAndActionItem,
        BinOp::BitAnd,
        "BitAndActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        BitOrActionItem,
        BinOp::BitOr,
        "BitOrActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        BitXorActionItem,
        BinOp::BitXor,
        "BitXorActionItem"
    );
    binop_as2!(ctx, item, any, EqActionItem, BinOp::Eq, "EqActionItem");
    binop_as2!(ctx, item, any, NeqActionItem, BinOp::Neq, "NeqActionItem");
    binop_as2!(
        ctx,
        item,
        any,
        StrictEqActionItem,
        BinOp::StrictEq,
        "StrictEqActionItem"
    );
    binop_as2!(
        ctx,
        item,
        any,
        StrictNeqActionItem,
        BinOp::StrictNeq,
        "StrictNeqActionItem"
    );
    binop_as2!(ctx, item, any, LtActionItem, BinOp::Lt, "LtActionItem");
    binop_as2!(ctx, item, any, LeActionItem, BinOp::Le, "LeActionItem");
    binop_as2!(ctx, item, any, GtActionItem, BinOp::Gt, "GtActionItem");
    binop_as2!(ctx, item, any, GeActionItem, BinOp::Ge, "GeActionItem");
    binop_as2!(ctx, item, any, InActionItem, BinOp::In, "InActionItem");
    binop_as2!(
        ctx,
        item,
        any,
        InstanceOfActionItem,
        BinOp::InstanceOf,
        "InstanceOfActionItem"
    );
    if let Some(v) = any.downcast_ref::<GetVariableActionItem>() {
        let name = convert_expr(ctx, v.name.as_ref());
        let computed = v.computed_value().map(|c| convert_expr(ctx, c));
        return Some((
            "GetVariableActionItem",
            Expr::at(ExprKind::GetVariable { name, computed }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetVariableActionItem>() {
        let name = convert_expr(ctx, v.name.as_ref());
        let target = Expr::new(ExprKind::GetVariable {
            name,
            computed: None,
        });
        let value = if v.compound_operator.is_some() {
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, x.as_ref()))
        } else {
            v.base().value.as_deref().map(|x| convert_expr(ctx, x))
        };
        return Some((
            "SetVariableActionItem",
            Expr::at(
                ExprKind::Assign {
                    target,
                    value,
                    compound: v.compound_operator.clone().map(|s| Rc::from(s.as_str())),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DirectValueActionItem>() {
        if let PushValue::Str(text) = &v.value {
            return Some((
                "DirectValueActionItem",
                Expr::at(ExprKind::Lit(Lit::Str(Rc::from(text.as_str()))), line),
            ));
        }
        return None;
    }
    None
}
