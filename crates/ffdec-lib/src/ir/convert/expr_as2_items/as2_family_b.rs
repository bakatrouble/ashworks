// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second half of the AS2 item dispatch chain (split from `mod.rs`).

use crate::graph::graph_target_item::GraphTargetItem;

use super::{
    CloneSpriteActionItem, ConvResult, ConvertCtx, DeleteActionItem, DirectValueActionItem,
    EnumerateActionItem, EnumeratedValueActionItem, Expr, ExprKind, GetPropertyActionItem,
    InitArrayActionItem, InitObjectActionItem, NewMethodActionItem, NewObjectActionItem,
    PrintActionItem, PrintAsBitmapActionItem, PrintAsBitmapNumActionItem, PrintNumActionItem,
    SetPropertyActionItem, StartDragActionItem, UnLoadMovieActionItem, UnLoadMovieNumActionItem,
    args, call_name, convert_delete, convert_expr, convert_init_object, convert_new_method,
    convert_start_drag, is_empty_string, name_expr, print_identifier, property_name, unary_call,
};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::item_enum::GraphItem;
use crate::graph::unit_arena::must_rc;

fn convert_unload_movie_items(
    ctx: &mut ConvertCtx<'_>,
    item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    if let Some(v) = any.as_item::<UnLoadMovieActionItem>() {
        return Some((
            "UnLoadMovieActionItem",
            unary_call(ctx, "unloadMovie", v.target_string, line),
        ));
    }
    if let Some(v) = any.as_item::<UnLoadMovieNumActionItem>() {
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

fn convert_object_creation_items(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.as_item::<CloneSpriteActionItem>() {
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
    if let Some(v) = any.as_item::<StartDragActionItem>() {
        return Some(("StartDragActionItem", convert_start_drag(ctx, v, line)));
    }
    if let Some(v) = any.as_item::<InitArrayActionItem>() {
        return Some((
            "InitArrayActionItem",
            Expr::at(ExprKind::ArrayLit(args(ctx, &v.values)), line),
        ));
    }
    if let Some(v) = any.as_item::<InitObjectActionItem>() {
        return Some(("InitObjectActionItem", convert_init_object(ctx, v, line)));
    }
    if let Some(v) = any.as_item::<NewObjectActionItem>() {
        let text = print_identifier(
            &must_rc(v.object_name)
                .as_item::<DirectValueActionItem>()
                .map_or_else(
                    || {
                        with_item(v.object_name, |item| {
                            item.tokens(ctx.shared(), ctx.state()).render_as2()
                        })
                        .unwrap_or_default()
                    },
                    |d| d.to_string_no_quotes(ctx.shared(), ctx.state()),
                ),
        );
        let callee = name_expr(&text, line);
        let args = args(ctx, &v.arguments);
        return Some((
            "NewObjectActionItem",
            Expr::at(ExprKind::New { callee, args }, line),
        ));
    }
    if let Some(v) = any.as_item::<NewMethodActionItem>() {
        return Some(("NewMethodActionItem", convert_new_method(ctx, v, line)));
    }
    if let Some(v) = any.as_item::<GetPropertyActionItem>() {
        let name = property_name(v.property_index);
        if is_empty_string(&must_rc(v.target)) {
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

fn convert_property_mutation_items(
    ctx: &mut ConvertCtx<'_>,
    _item_id: ItemId,
    any: &GraphItem,
    line: i32,
) -> ConvResult {
    if let Some(v) = any.as_item::<SetPropertyActionItem>() {
        let name = property_name(v.property_index);
        if is_empty_string(&must_rc(v.target)) {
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
    if let Some(v) = any.as_item::<DeleteActionItem>() {
        return Some(("DeleteActionItem", convert_delete(ctx, v, line)));
    }
    if let Some(v) = any.as_item::<EnumerateActionItem>() {
        return Some((
            "EnumerateActionItem",
            unary_call(ctx, "§§enumerate", v.object, line),
        ));
    }
    if any.as_item::<EnumeratedValueActionItem>().is_some() {
        return Some((
            "EnumeratedValueActionItem",
            call_name("§§enumeration", Vec::new(), line),
        ));
    }
    None
}

pub(super) fn convert_family_b(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    let line = item.get_line();
    let r = convert_unload_movie_items(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = convert_object_creation_items(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = convert_property_mutation_items(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = super::unary_items::convert_typeof_and_inc_dec(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    let r = super::unary_items::convert_pre_inc_dec_unary(ctx, item_id, any, line);
    if r.is_some() {
        return r;
    }
    super::super::expr_as2_clauses::convert_family(ctx, item_id)
}
