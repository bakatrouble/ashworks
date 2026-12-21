// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second half of the AS2 item dispatch chain (split from `mod.rs`).

use super::{
    As2PreDecrementActionItem, As2PreIncrementActionItem, CloneSpriteActionItem, ConvResult,
    ConvertCtx, DecrementActionItem, DeleteActionItem, DirectValueActionItem, EnumerateActionItem,
    EnumeratedValueActionItem, Expr, ExprKind, GetPropertyActionItem, GraphTargetItem,
    IncrementActionItem, InitArrayActionItem, InitObjectActionItem, MBStringLengthActionItem,
    NewMethodActionItem, NewObjectActionItem, PostDecrementActionItem, PostIncrementActionItem,
    PrintActionItem, PrintAsBitmapActionItem, PrintAsBitmapNumActionItem, PrintNumActionItem,
    SetPropertyActionItem, StartDragActionItem, TernarOpItem, TypeOfActionItem,
    UnLoadMovieActionItem, UnLoadMovieNumActionItem, UnOp, UnaryOpItemBase, args, call_name,
    convert_delete, convert_expr, convert_init_object, convert_new_method, convert_start_drag,
    int_expr, is_empty_string, name_expr, print_identifier, property_name, unary_call,
};

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "AS2 command dispatch chain"
)]
pub(super) fn convert_family_b(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    if let Some(v) = any.downcast_ref::<UnLoadMovieActionItem>() {
        return Some((
            "UnLoadMovieActionItem",
            unary_call(
                ctx,
                "unloadMovie",
                &std::rc::Rc::new(crate::graph::item_arena::clone_id(v.target_string)),
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<UnLoadMovieNumActionItem>() {
        return Some((
            "UnLoadMovieNumActionItem",
            unary_call(
                ctx,
                "unloadMovieNum",
                &std::rc::Rc::new(crate::graph::item_arena::clone_id(v.num)),
                line,
            ),
        ));
    }
    two_operand_as2!(
        ctx,
        item,
        any,
        PrintActionItem,
        "print",
        "PrintActionItem",
        target,
        bounding_box
    );
    two_operand_as2!(
        ctx,
        item,
        any,
        PrintNumActionItem,
        "printNum",
        "PrintNumActionItem",
        num,
        bounding_box
    );
    two_operand_as2!(
        ctx,
        item,
        any,
        PrintAsBitmapActionItem,
        "printAsBitmap",
        "PrintAsBitmapActionItem",
        target,
        bounding_box
    );
    two_operand_as2!(
        ctx,
        item,
        any,
        PrintAsBitmapNumActionItem,
        "printAsBitmapNum",
        "PrintAsBitmapNumActionItem",
        num,
        bounding_box
    );
    if let Some(v) = any.downcast_ref::<CloneSpriteActionItem>() {
        return Some((
            "CloneSpriteActionItem",
            call_name(
                "duplicateMovieClip",
                vec![
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.target)),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.source)),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.depth)),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<StartDragActionItem>() {
        return Some(("StartDragActionItem", convert_start_drag(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<InitArrayActionItem>() {
        return Some((
            "InitArrayActionItem",
            Expr::at(ExprKind::ArrayLit(args(ctx, &v.values)), line),
        ));
    }
    if let Some(v) = any.downcast_ref::<InitObjectActionItem>() {
        return Some(("InitObjectActionItem", convert_init_object(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<NewObjectActionItem>() {
        let text = print_identifier(
            &crate::graph::unit_arena::must_rc(v.object_name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_else(
                    || {
                        crate::graph::item_arena::with_item(v.object_name, |item| {
                            item.tokens(ctx.ld()).render_as2()
                        })
                        .unwrap_or_default()
                    },
                    |d| d.to_string_no_quotes(ctx.ld()),
                ),
        );
        let callee = name_expr(&text, line);
        let args = args(ctx, &v.arguments);
        return Some((
            "NewObjectActionItem",
            Expr::at(ExprKind::New { callee, args }, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<NewMethodActionItem>() {
        return Some(("NewMethodActionItem", convert_new_method(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<GetPropertyActionItem>() {
        let name = property_name(v.property_index);
        if is_empty_string(&**crate::graph::unit_arena::must_rc(v.target)) {
            return Some(("GetPropertyActionItem", name_expr(name, line)));
        }
        return Some((
            "GetPropertyActionItem",
            call_name(
                "getProperty",
                vec![
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.target)),
                    name_expr(name, line),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetPropertyActionItem>() {
        let name = property_name(v.property_index);
        if is_empty_string(&**crate::graph::unit_arena::must_rc(v.target)) {
            return Some((
                "SetPropertyActionItem",
                Expr::at(
                    ExprKind::Assign {
                        target: name_expr(name, line),
                        value: Some(convert_expr(ctx, &**v.value())),
                        compound: None,
                        ty: None,
                        declared_ty: None,
                        init_property: false,
                    },
                    line,
                ),
            ));
        }
        return Some((
            "SetPropertyActionItem",
            call_name(
                "setProperty",
                vec![
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.target)),
                    name_expr(name, line),
                    convert_expr(ctx, &**v.value()),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DeleteActionItem>() {
        return Some(("DeleteActionItem", convert_delete(ctx, v, line)));
    }
    if let Some(v) = any.downcast_ref::<EnumerateActionItem>() {
        return Some((
            "EnumerateActionItem",
            unary_call(
                ctx,
                "§§enumerate",
                &std::rc::Rc::new(crate::graph::item_arena::clone_id(v.object)),
                line,
            ),
        ));
    }
    if any.downcast_ref::<EnumeratedValueActionItem>().is_some() {
        return Some((
            "EnumeratedValueActionItem",
            call_name("§§enumeration", Vec::new(), line),
        ));
    }
    if let Some(v) = any.downcast_ref::<TypeOfActionItem>() {
        let operand = convert_expr(ctx, &**v.value());
        return Some((
            "TypeOfActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::TypeOf,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<MBStringLengthActionItem>() {
        let operand = convert_expr(ctx, &**v.value());
        let wrapped = if matches!(
            &operand.kind,
            ExprKind::Binary { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Conditional { .. }
                | ExprKind::Assign { .. }
                | ExprKind::Comma(_)
        ) {
            Expr::at(ExprKind::Paren(operand), line)
        } else {
            operand
        };
        return Some((
            "MBStringLengthActionItem",
            call_name("mblength", vec![wrapped], line),
        ));
    }
    if let Some(v) = any.downcast_ref::<IncrementActionItem>() {
        return Some((
            "IncrementActionItem",
            Expr::at(
                ExprKind::Binary {
                    op: crate::ir::ops::BinOp::Add,
                    left: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
                    right: int_expr(1, line),
                    coerce_left: None,
                    coerce_right: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<DecrementActionItem>() {
        return Some((
            "DecrementActionItem",
            Expr::at(
                ExprKind::Binary {
                    op: crate::ir::ops::BinOp::Sub,
                    left: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
                    right: int_expr(1, line),
                    coerce_left: None,
                    coerce_right: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<PostIncrementActionItem>() {
        return Some((
            "PostIncrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostInc,
                    operand: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<PostDecrementActionItem>() {
        return Some((
            "PostDecrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PostDec,
                    operand: convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object)),
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<As2PreIncrementActionItem>() {
        let operand = v.unary_base().value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "PreIncrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreInc,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<As2PreDecrementActionItem>() {
        let operand = v.unary_base().value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "PreDecrementActionItem",
            Expr::at(
                ExprKind::Unary {
                    op: UnOp::PreDec,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<UnaryOpItemBase>() {
        let op = match v.operator.as_str() {
            "-" => UnOp::Neg,
            "+" => UnOp::Plus,
            "!" => UnOp::Not,
            "~" => UnOp::BitNot,
            "typeof " => UnOp::TypeOf,
            "++" => UnOp::PreInc,
            "--" => UnOp::PreDec,
            _ => return None,
        };
        let operand = v.value().map_or_else(
            || Expr::new(ExprKind::Empty),
            |x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(x)),
        );
        return Some((
            "UnaryOpItemBase",
            Expr::at(
                ExprKind::Unary {
                    op,
                    operand,
                    ty: None,
                },
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<TernarOpItem>() {
        let _ = v;
        return None;
    }
    super::super::expr_as2_clauses::convert_family(ctx, item)
}
