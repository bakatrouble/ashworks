// SPDX-License-Identifier: LGPL-3.0-or-later
//! Middle part of the AS2 item dispatch chain (split from `mod.rs`).

use super::{
    ConvResult, ConvertCtx, EnumerationAssignmentValueActionItem, FSCommand2ActionItem,
    FSCommandActionItem, GetURL2ActionItem, GetURLActionItem, GotoFrame2ActionItem,
    GotoFrameActionItem, GotoLabelActionItem, GraphTargetItem, LoadMovieActionItem,
    LoadMovieNumActionItem, LoadVariablesActionItem, LoadVariablesNumActionItem,
    MBStringExtractActionItem, SetTarget2ActionItem, SetTargetActionItem, StringExtractActionItem,
    args, call_name, convert_expr, int_expr, load_like, str_expr, unary_call,
};

#[expect(clippy::too_many_lines, reason = "AS2 command dispatch chain")]
pub(super) fn convert_family_c(ctx: &mut ConvertCtx<'_>, item: &dyn GraphTargetItem) -> ConvResult {
    let any = item.as_any();
    let line = item.get_line();
    literal_as2!(
        ctx,
        item,
        any,
        EnumerationAssignmentValueActionItem,
        "§§enum_assign",
        "EnumerationAssignmentValueActionItem"
    );
    if let Some(v) = any.downcast_ref::<StringExtractActionItem>() {
        return Some((
            "StringExtractActionItem",
            call_name(
                "substring",
                vec![
                    convert_expr(ctx, &**v.value()),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.index)),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.count)),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<MBStringExtractActionItem>() {
        return Some((
            "MBStringExtractActionItem",
            call_name(
                "mbsubstring",
                vec![
                    convert_expr(ctx, &**v.value()),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.index)),
                    convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.count)),
                ],
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<FSCommandActionItem>() {
        let mut list = vec![convert_expr(
            ctx,
            &**crate::graph::unit_arena::must_rc(v.command),
        )];
        if let Some(p) = &v.parameter {
            list.push(convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*p)));
        }
        return Some(("FSCommandActionItem", call_name("fscommand", list, line)));
    }
    if let Some(v) = any.downcast_ref::<FSCommand2ActionItem>() {
        let list = args(ctx, &v.arguments);
        return Some(("FSCommand2ActionItem", call_name("fscommand2", list, line)));
    }
    if let Some(v) = any.downcast_ref::<GotoFrame2ActionItem>() {
        let mut list = Vec::new();
        if v.scene_bias_flag {
            list.push(int_expr(v.scene_bias, line));
        }
        list.push(convert_expr(
            ctx,
            &**crate::graph::unit_arena::must_rc(v.frame),
        ));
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
    if let Some(v) = any.downcast_ref::<GotoFrameActionItem>() {
        return Some((
            "GotoFrameActionItem",
            call_name("gotoAndStop", vec![int_expr(v.frame + 1, line)], line),
        ));
    }
    if let Some(v) = any.downcast_ref::<GotoLabelActionItem>() {
        return Some((
            "GotoLabelActionItem",
            call_name("gotoAndStop", vec![str_expr(&v.label, line)], line),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetTargetActionItem>() {
        return Some((
            "SetTargetActionItem",
            call_name("tellTarget", vec![str_expr(&v.target, line)], line),
        ));
    }
    if let Some(v) = any.downcast_ref::<SetTarget2ActionItem>() {
        return Some((
            "SetTarget2ActionItem",
            unary_call(
                ctx,
                "tellTarget",
                &std::rc::Rc::new(crate::graph::item_arena::clone_id(v.target)),
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<GetURLActionItem>() {
        let mut list = vec![str_expr(&v.url_string, line)];
        if !v.target_string.is_empty() {
            list.push(str_expr(&v.target_string, line));
        }
        return Some(("GetURLActionItem", call_name("getURL", list, line)));
    }
    if let Some(v) = any.downcast_ref::<GetURL2ActionItem>() {
        return Some((
            "GetURL2ActionItem",
            load_like(
                ctx,
                "getURL",
                &**crate::graph::unit_arena::must_rc(v.url_string),
                &**crate::graph::unit_arena::must_rc(v.target_string),
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<LoadMovieActionItem>() {
        return Some((
            "LoadMovieActionItem",
            load_like(
                ctx,
                "loadMovie",
                &**crate::graph::unit_arena::must_rc(v.url_string),
                &**crate::graph::unit_arena::must_rc(v.target_string),
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<LoadMovieNumActionItem>() {
        return Some((
            "LoadMovieNumActionItem",
            load_like(
                ctx,
                "loadMovieNum",
                &**crate::graph::unit_arena::must_rc(v.url_string),
                &**crate::graph::unit_arena::must_rc(v.num),
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<LoadVariablesActionItem>() {
        return Some((
            "LoadVariablesActionItem",
            load_like(
                ctx,
                "loadVariables",
                &**crate::graph::unit_arena::must_rc(v.url_string),
                &**crate::graph::unit_arena::must_rc(v.target_string),
                v.method,
                line,
            ),
        ));
    }
    if let Some(v) = any.downcast_ref::<LoadVariablesNumActionItem>() {
        return Some((
            "LoadVariablesNumActionItem",
            load_like(
                ctx,
                "loadVariablesNum",
                &**crate::graph::unit_arena::must_rc(v.url_string),
                &**crate::graph::unit_arena::must_rc(v.num),
                v.method,
                line,
            ),
        ));
    }
    super::part_b::convert_family_b(ctx, item)
}
