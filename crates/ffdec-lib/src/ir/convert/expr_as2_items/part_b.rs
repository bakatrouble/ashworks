// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second half of the AS2 item dispatch chain (split from `mod.rs`).

use super::{
    CloneSpriteActionItem, ConvResult, ConvertCtx, DeleteActionItem, DirectValueActionItem,
    EnumerateActionItem, EnumeratedValueActionItem, Expr, ExprKind, GetPropertyActionItem,
    GraphTargetItem, InitArrayActionItem, InitObjectActionItem, NewMethodActionItem,
    NewObjectActionItem, PrintActionItem, PrintAsBitmapActionItem, PrintAsBitmapNumActionItem,
    PrintNumActionItem, SetPropertyActionItem, StartDragActionItem, UnLoadMovieActionItem,
    UnLoadMovieNumActionItem, args, call_name, convert_delete, convert_expr, convert_init_object,
    convert_new_method, convert_start_drag, is_empty_string, name_expr, print_identifier,
    property_name, unary_call,
};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

fn phase_family_b_early(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
    any: &dyn std::any::Any,
    line: i32,
) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &**item_rc;
    if let Some(v) = any.downcast_ref::<UnLoadMovieActionItem>() {
        return Some((
            "UnLoadMovieActionItem",
            unary_call(ctx, "unloadMovie", v.target_string, line),
        ));
    }
    if let Some(v) = any.downcast_ref::<UnLoadMovieNumActionItem>() {
        return Some((
            "UnLoadMovieNumActionItem",
            unary_call(ctx, "unloadMovieNum", v.num, line),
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
    None
}

fn phase_family_b_mid_a(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &dyn std::any::Any,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.downcast_ref::<CloneSpriteActionItem>() {
        return Some((
            "CloneSpriteActionItem",
            call_name(
                "duplicateMovieClip",
                vec![
                    convert_expr(ctx, v.target),
                    convert_expr(ctx, v.source),
                    convert_expr(ctx, v.depth),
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
            &must_rc(v.object_name)
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_else(
                    || {
                        with_item(v.object_name, |item| item.tokens(ctx.ld()).render_as2())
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
        if is_empty_string(&**must_rc(v.target)) {
            return Some(("GetPropertyActionItem", name_expr(name, line)));
        }
        return Some((
            "GetPropertyActionItem",
            call_name(
                "getProperty",
                vec![convert_expr(ctx, v.target), name_expr(name, line)],
                line,
            ),
        ));
    }
    None
}

fn phase_family_b_mid_b(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &dyn std::any::Any,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.downcast_ref::<SetPropertyActionItem>() {
        let name = property_name(v.property_index);
        if is_empty_string(&**must_rc(v.target)) {
            return Some((
                "SetPropertyActionItem",
                Expr::at(
                    ExprKind::Assign {
                        target: name_expr(name, line),
                        value: Some(convert_expr(ctx, v.base().value_required())),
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
                    convert_expr(ctx, v.target),
                    name_expr(name, line),
                    convert_expr(ctx, v.base().value_required()),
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
            unary_call(ctx, "§§enumerate", v.object, line),
        ));
    }
    if any.downcast_ref::<EnumeratedValueActionItem>().is_some() {
        return Some((
            "EnumeratedValueActionItem",
            call_name("§§enumeration", Vec::new(), line),
        ));
    }
    None
}

pub(super) fn convert_family_b(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &**item_rc;
    let any = item.as_any();
    let line = item.get_line();
    let r = phase_family_b_early(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = phase_family_b_mid_a(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = phase_family_b_mid_b(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = super::part_b_late::phase_family_b_late(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = super::part_b_late::phase_family_b_tail(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    super::super::expr_as2_clauses::convert_family(ctx, item_id)
}
