// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converter: AS2 operations, variables, members, calls and direct
//! values (split of `convert/expr2.rs`/`expr3.rs`).

use std::rc::Rc;

use crate::flash::action::model::action_item::{is_valid_name, print_identifier};
use crate::flash::action::model::as2_class_member_scope::As2ClassMemberScope;
use crate::flash::action::model::call_function_action_item::CallFunctionActionItem;
use crate::flash::action::model::call_method_action_item::CallMethodActionItem;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::operations::{
    AddActionItem, AndActionItem, BitAndActionItem, BitOrActionItem, BitXorActionItem,
    DivideActionItem, EqActionItem, GeActionItem, GtActionItem, InActionItem, InstanceOfActionItem,
    LeActionItem, LtActionItem, ModuloActionItem, MultiplyActionItem, NeqActionItem, OrActionItem,
    StrictEqActionItem, StrictNeqActionItem, StringAddActionItem, SubtractActionItem,
};
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::store_register_action_item::StoreRegisterActionItem;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::ecma::number_to_string;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op_item::BinaryOpItemBase;

use super::{ConvertCtx, convert_expr};
use crate::flash::action::model::operations::subtract_action_item::left_is_zero;
use crate::ir::expr::{ExprKind, Lit};
use crate::ir::ops::{BinOp, UnOp};
use crate::ir::{Expr, ExprRef};

type ConvResult = Option<(&'static str, ExprRef)>;

pub(super) fn name_expr(text: &str, line: i32) -> ExprRef {
    Expr::at(
        ExprKind::NameExpr {
            text: Rc::from(text),
            name: None,
            namespace: None,
        },
        line,
    )
}

pub(super) fn str_expr(text: &str, line: i32) -> ExprRef {
    Expr::at(ExprKind::Lit(Lit::Str(Rc::from(text))), line)
}

pub(super) fn int_expr(value: i32, line: i32) -> ExprRef {
    Expr::at(
        ExprKind::Lit(Lit::Int(value, Rc::from(value.to_string()), false)),
        line,
    )
}

pub(super) fn call_name(name: &str, args: Vec<ExprRef>, line: i32) -> ExprRef {
    Expr::at(
        ExprKind::Call {
            callee: name_expr(name, line),
            args,
            receiver: None,
        },
        line,
    )
}

fn direct_display(v: &DirectValueActionItem, ctx: &ConvertCtx<'_>) -> String {
    v.to_string_no_quotes(ctx.ld())
}

fn binary_as2(
    ctx: &mut ConvertCtx<'_>,
    item: &dyn GraphTargetItem,
    op: BinOp,
    base: &BinaryOpItemBase,
) -> ExprRef {
    Expr::at(
        ExprKind::Binary {
            op,
            left: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(base.left_side)),
            right: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(base.right_side)),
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

fn convert_get_variable(ctx: &mut ConvertCtx<'_>, v: &GetVariableActionItem, line: i32) -> ExprRef {
    let name_rc = crate::graph::unit_arena::must_rc(v.name);
    let direct = name_rc.as_any().downcast_ref::<DirectValueActionItem>();
    if let Some(d) = direct
        && v.print_obfuscated_name
    {
        let text = print_identifier(&direct_display(d, ctx));
        return Expr::at(
            ExprKind::GetVariable {
                name: name_expr(&text, line),
                computed: v.computed_value().map(|c| convert_expr(ctx, c)),
            },
            line,
        );
    }
    let valid_string = direct.is_some_and(|d| {
        d.is_string() && is_valid_name(&direct_display(d, ctx), &["this", "super"])
    });
    if valid_string && let Some(d) = direct {
        let raw = d.get_as_string().unwrap_or_default();
        return Expr::at(
            ExprKind::GetVariable {
                name: name_expr(&raw, line),
                computed: v.computed_value().map(|c| convert_expr(ctx, c)),
            },
            line,
        );
    }
    let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.name));
    Expr::at(
        ExprKind::GetVariable {
            name: call_name("eval", vec![name], line),
            computed: v.computed_value().map(|c| convert_expr(ctx, c)),
        },
        line,
    )
}

fn convert_set_variable(ctx: &mut ConvertCtx<'_>, v: &SetVariableActionItem, line: i32) -> ExprRef {
    let name_rc = crate::graph::unit_arena::must_rc(v.name);
    let direct = name_rc.as_any().downcast_ref::<DirectValueActionItem>();
    let valid_name = direct.is_some_and(|d| {
        d.is_string() && is_valid_name(&direct_display(d, ctx), &["this", "super"])
    });
    let result_needed = v
        .value()
        .as_any()
        .downcast_ref::<StoreRegisterActionItem>()
        .is_some_and(|item| item.temporary);
    if valid_name || result_needed {
        let name_text = direct.map_or_default(|d| print_identifier(&direct_display(d, ctx)));
        let target = name_expr(&name_text, line);
        let (value, compound) = if let Some(op) = &v.compound_operator {
            (
                v.compound_value
                    .as_ref()
                    .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*x))),
                Some(Rc::from(op.as_str())),
            )
        } else {
            (
                v.base()
                    .value
                    .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x))),
                None,
            )
        };
        return Expr::at(
            ExprKind::Assign {
                target,
                value,
                compound,
                ty: None,
                declared_ty: None,
                init_property: false,
            },
            line,
        );
    }
    let name = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.name));
    let value = v.base().value.map_or_else(
        || Expr::new(ExprKind::Empty),
        |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
    );
    call_name("set", vec![name, value], line)
}

pub(super) fn direct_value_expr(
    ctx: &ConvertCtx<'_>,
    v: &DirectValueActionItem,
    line: i32,
) -> ExprRef {
    let lit = match &v.value {
        PushValue::Str(text) => Lit::Str(Rc::from(text.as_str())),
        PushValue::Constant(index) => Lit::Str(Rc::from(v.resolve_constant(index.index).as_str())),
        PushValue::Float(number) => Lit::Number(f64::from(*number)),
        PushValue::Double(number) => Lit::Number(*number),
        PushValue::Int(number) => {
            // Push ints are 32-bit values; larger ones print as numbers.
            #[expect(
                clippy::cast_precision_loss,
                reason = "ints beyond i32 print as numbers; AS2 numbers are doubles"
            )]
            let as_f64 = i32::try_from(*number).map_or_else(|_| *number as f64, f64::from);
            if let Ok(int) = i32::try_from(*number) {
                Lit::Int(int, Rc::from(number_to_string(as_f64).as_str()), false)
            } else {
                Lit::Number(as_f64)
            }
        }
        PushValue::Null => Lit::Null,
        PushValue::Undefined => Lit::Undefined,
        PushValue::Bool(flag) => Lit::Bool(*flag),
        PushValue::Register(_) => {
            return name_expr(&direct_display(v, ctx), line);
        }
    };
    Expr::at(ExprKind::Lit(lit), line)
}

mod members;
use members::{convert_call_function, convert_call_method, convert_member, convert_set_member};

/// Family dispatch: AS2 operations/variables/members/calls.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "converter dispatch chain"
)]
pub(super) fn convert_family(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    binop_as2!(ctx, item, any, AddActionItem, BinOp::Add, "AddActionItem");
    if let Some(v) = any.downcast_ref::<SubtractActionItem>()
        && crate::graph::item_arena::with_item(v.binary_base().left_side, |i| left_is_zero(i))
            .unwrap_or(false)
    {
        // `0 - x` prints as unary minus (Java SubtractActionItem).
        let operand = convert_expr(
            ctx,
            &**crate::graph::unit_arena::must_rc(v.binary_base().right_side),
        );
        let negated = Expr::at(
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
                ty: None,
            },
            line,
        );
        return Some(("SubtractActionItem", negated));
    }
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
    binop_as2!(
        ctx,
        item,
        any,
        AndActionItem,
        BinOp::As2And,
        "AndActionItem"
    );
    binop_as2!(ctx, item, any, OrActionItem, BinOp::As2Or, "OrActionItem");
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
        return Some(("GetVariableActionItem", convert_get_variable(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<SetVariableActionItem>() {
        return Some(("SetVariableActionItem", convert_set_variable(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<DirectValueActionItem>() {
        return Some(("DirectValueActionItem", direct_value_expr(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<GetMemberActionItem>() {
        return Some(("GetMemberActionItem", convert_member(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<SetMemberActionItem>() {
        return Some(("SetMemberActionItem", convert_set_member(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<CallFunctionActionItem>() {
        return Some((
            "CallFunctionActionItem",
            convert_call_function(ctx, v, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<CallMethodActionItem>() {
        return Some(("CallMethodActionItem", convert_call_method(ctx, v, line)));
    }
    super::expr_as2_items::convert_family(ctx, item)
}
