// SPDX-License-Identifier: LGPL-3.0-or-later
//! Middle part of the AS2 item dispatch chain (split from `mod.rs`).

use crate::graph::graph_target_item::GraphTargetItem;

use super::{
    ConvResult, ConvertCtx, EnumerationAssignmentValueActionItem, FSCommand2ActionItem,
    FSCommandActionItem, GetURL2ActionItem, GetURLActionItem, GotoFrame2ActionItem,
    GotoFrameActionItem, GotoLabelActionItem, LoadMovieActionItem, LoadMovieNumActionItem,
    LoadVariablesActionItem, LoadVariablesNumActionItem, MBStringExtractActionItem,
    SetTarget2ActionItem, SetTargetActionItem, StringExtractActionItem, args, call_name,
    convert_expr, int_expr, load_like, str_expr, unary_call,
};
use crate::graph::item_arena::ItemId;
use crate::graph::unit_arena::must_rc;

pub(super) fn convert_family_c(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    let line = item.get_line();
    literal_as2!(
        ctx,
        item,
        any,
        EnumerationAssignmentValueActionItem,
        "§§enum_assign",
        "EnumerationAssignmentValueActionItem"
    );
    if let Some(v) = any.as_item::<StringExtractActionItem>() {
        return Some((
            "StringExtractActionItem",
            call_name(
                "substring",
                vec![
                    convert_expr(ctx, v.base().value_required()),
                    convert_expr(ctx, v.index),
                    convert_expr(ctx, v.count),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<MBStringExtractActionItem>() {
        return Some((
            "MBStringExtractActionItem",
            call_name(
                "mbsubstring",
                vec![
                    convert_expr(ctx, v.base().value_required()),
                    convert_expr(ctx, v.index),
                    convert_expr(ctx, v.count),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<FSCommandActionItem>() {
        let mut list = vec![convert_expr(ctx, v.command)];
        if let Some(p) = &v.parameter {
            list.push(convert_expr(ctx, *p));
        }
        return Some(("FSCommandActionItem", call_name("fscommand", list, line)));
    }
    if let Some(v) = any.as_item::<FSCommand2ActionItem>() {
        let list = args(ctx, &v.arguments);
        return Some(("FSCommand2ActionItem", call_name("fscommand2", list, line)));
    }
    if let Some(v) = any.as_item::<GotoFrame2ActionItem>() {
        let mut list = Vec::new();
        if v.scene_bias_flag {
            list.push(int_expr(v.scene_bias, line));
        }
        list.push(convert_expr(ctx, v.frame));
        return Some((
            "GotoFrame2ActionItem",
            call_name(
                if v.play_flag {
                    "gotoAndPlay"
                } else {
                    "gotoAndStop"
                },
                list,
                line,
            ),
        ));
    }
    if let Some(result) = convert_navigation_items(ctx, item_id) {
        return Some(result);
    }
    super::as2_family_b::convert_family_b(ctx, item_id)
}

/// Tail of [`convert_family_c`].
fn convert_navigation_items(ctx: &mut ConvertCtx<'_>, item_id: ItemId) -> ConvResult {
    let item_rc = must_rc(item_id);
    let item = &*item_rc;
    let any = item;
    let line = item.get_line();
    if let Some(v) = any.as_item::<GotoFrameActionItem>() {
        return Some((
            "GotoFrameActionItem",
            call_name("gotoAndStop", vec![int_expr(v.frame + 1, line)], line),
        ));
    }
    if let Some(v) = any.as_item::<GotoLabelActionItem>() {
        return Some((
            "GotoLabelActionItem",
            call_name("gotoAndStop", vec![str_expr(&v.label, line)], line),
        ));
    }
    if let Some(v) = any.as_item::<SetTargetActionItem>() {
        return Some((
            "SetTargetActionItem",
            call_name("tellTarget", vec![str_expr(&v.target, line)], line),
        ));
    }
    if let Some(v) = any.as_item::<SetTarget2ActionItem>() {
        return Some((
            "SetTarget2ActionItem",
            unary_call(ctx, "tellTarget", v.target, line),
        ));
    }
    if let Some(v) = any.as_item::<GetURLActionItem>() {
        let mut list = vec![str_expr(&v.url_string, line)];
        if !v.target_string.is_empty() {
            list.push(str_expr(&v.target_string, line));
        }
        return Some(("GetURLActionItem", call_name("getURL", list, line)));
    }
    if let Some(v) = any.as_item::<GetURL2ActionItem>() {
        return Some((
            "GetURL2ActionItem",
            load_like(ctx, "getURL", v.url_string, v.target_string, v.method, line),
        ));
    }
    if let Some(v) = any.as_item::<LoadMovieActionItem>() {
        return Some((
            "LoadMovieActionItem",
            load_like(
                ctx,
                "loadMovie",
                v.url_string,
                v.target_string,
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<LoadMovieNumActionItem>() {
        return Some((
            "LoadMovieNumActionItem",
            load_like(ctx, "loadMovieNum", v.url_string, v.num, v.method, line),
        ));
    }
    if let Some(v) = any.as_item::<LoadVariablesActionItem>() {
        return Some((
            "LoadVariablesActionItem",
            load_like(
                ctx,
                "loadVariables",
                v.url_string,
                v.target_string,
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.as_item::<LoadVariablesNumActionItem>() {
        return Some((
            "LoadVariablesNumActionItem",
            load_like(ctx, "loadVariablesNum", v.url_string, v.num, v.method, line),
        ));
    }
    None
}
