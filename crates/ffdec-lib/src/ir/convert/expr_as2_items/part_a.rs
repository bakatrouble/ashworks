// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 item conversion helpers (split from `mod.rs`).

use super::{
    As2ClassMemberScope, ConvertCtx, DeleteActionItem, DirectValueActionItem, Expr, ExprKind,
    ExprRef, GraphTargetItem, InitObjectActionItem, NewMethodActionItem, ObjectPair, PushValue, Rc,
    StartDragActionItem, args, call_name, convert_expr, direct_value_expr, is_valid_name,
    name_expr, print_identifier, str_expr, to_number_as2,
};

pub(super) fn load_like(
    ctx: &mut ConvertCtx<'_>,
    printed: &str,
    url: &dyn GraphTargetItem,
    second: &dyn GraphTargetItem,
    method: i32,
    line: i32,
) -> ExprRef {
    let mut list = vec![convert_expr(ctx, url), convert_expr(ctx, second)];
    let suffix = match method {
        1 => Some("GET"),
        2 => Some("POST"),
        _ => None,
    };
    if let Some(text) = suffix {
        list.push(str_expr(text, line));
    }
    call_name(printed, list, line)
}

pub(super) fn convert_init_object(
    ctx: &mut ConvertCtx<'_>,
    v: &InitObjectActionItem,
    line: i32,
) -> ExprRef {
    let mut pairs = Vec::with_capacity(v.values.len());
    for index in (0..v.values.len()).rev() {
        let name_item = &v.names[index];
        let simple_direct = name_item
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some_and(crate::graph::simple_value::SimpleValue::is_simple_value);
        let direct = name_item
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .filter(|_| simple_direct);
        let (name, name_paren) = if let Some(d) = direct {
            let raw = d.to_string_no_quotes(ctx.ld());
            (name_expr(&print_identifier(&raw), line), false)
        } else {
            (convert_expr(ctx, name_item.as_ref()), true)
        };
        let value = convert_expr(ctx, v.values[index].as_ref());
        pairs.push(ObjectPair {
            name,
            name_paren,
            value,
        });
    }
    Expr::at(ExprKind::ObjectLit(pairs), line)
}

pub(super) fn convert_new_method(
    ctx: &mut ConvertCtx<'_>,
    v: &NewMethodActionItem,
    line: i32,
) -> ExprRef {
    let receiver = convert_expr(ctx, v.script_object.as_ref());
    let args = args(ctx, &v.arguments);
    let direct = v
        .method_name
        .as_any()
        .downcast_ref::<DirectValueActionItem>();
    let blank = direct.is_some_and(|d| {
        matches!(d.value, PushValue::Undefined)
            || matches!(&d.value, PushValue::Str(text) if text.is_empty())
    });
    let callee = if As2ClassMemberScope::can_shorten(
        v.script_object.as_ref(),
        v.method_name.as_ref(),
        ctx.ld(),
    ) {
        let text = direct.map_or_default(|d| d.to_string_no_quotes(ctx.ld()));
        name_expr(&text, line)
    } else if blank {
        receiver
    } else if let Some(d) = direct {
        match &d.value {
            PushValue::Undefined => receiver,
            PushValue::Str(_) if is_valid_name(&d.to_string_no_quotes(ctx.ld()), &[]) => {
                let text = d.to_string_no_quotes(ctx.ld());
                Expr::at(
                    ExprKind::Member {
                        base: Some(receiver),
                        display: Rc::from(text.as_str()),
                        dot: true,
                        null_cond: false,
                        eval_name: None,
                        ty: None,
                        call_type: None,
                        name: None,
                        namespace: None,
                    },
                    line,
                )
            }
            _ => {
                let index = convert_expr(ctx, v.method_name.as_ref());
                Expr::at(
                    ExprKind::Index {
                        base: receiver,
                        index,
                    },
                    line,
                )
            }
        }
    } else {
        let index = convert_expr(ctx, v.method_name.as_ref());
        Expr::at(
            ExprKind::Index {
                base: receiver,
                index,
            },
            line,
        )
    };
    Expr::at(ExprKind::New { callee, args }, line)
}

pub(super) fn constraining_zero(item: &dyn GraphTargetItem) -> bool {
    let literal = item
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some()
        || item
            .as_any()
            .downcast_ref::<crate::graph::model::true_item::TrueItem>()
            .is_some()
        || item
            .as_any()
            .downcast_ref::<crate::graph::model::false_item::FalseItem>()
            .is_some();
    literal
        && item
            .get_result()
            .is_some_and(|result| to_number_as2(&result).to_bits() == 0.0f64.to_bits())
}

pub(super) fn convert_start_drag(
    ctx: &mut ConvertCtx<'_>,
    v: &StartDragActionItem,
    line: i32,
) -> ExprRef {
    let mut list = vec![
        convert_expr(ctx, v.target.as_ref()),
        convert_expr(ctx, v.lock_center.as_ref()),
    ];
    if !constraining_zero(v.constrain.as_ref()) {
        for item in [v.x1.as_ref(), v.y1.as_ref(), v.x2.as_ref(), v.y2.as_ref()]
            .into_iter()
            .flatten()
        {
            list.push(convert_expr(ctx, item.as_ref()));
        }
    }
    call_name("startDrag", list, line)
}

pub(super) fn convert_delete(ctx: &mut ConvertCtx<'_>, v: &DeleteActionItem, line: i32) -> ExprRef {
    let target = if let Some(object) = &v.object {
        if As2ClassMemberScope::can_shorten(object.as_ref(), v.property_name.as_ref(), ctx.ld()) {
            let text = v
                .property_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_default(|d| d.to_string_no_quotes(ctx.ld()));
            name_expr(&text, line)
        } else {
            let base = if let Some(d) = object.as_any().downcast_ref::<DirectValueActionItem>() {
                direct_value_expr(ctx, d, line)
            } else {
                convert_expr(ctx, object.as_ref())
            };
            let direct = v
                .property_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>();
            let direct_string = direct.is_some_and(DirectValueActionItem::is_string);
            if direct_string
                && is_valid_name(
                    &direct.map_or_default(|d| d.to_string_no_quotes(ctx.ld())),
                    &[],
                )
            {
                let text = direct
                    .and_then(DirectValueActionItem::get_as_string)
                    .unwrap_or_default();
                Expr::at(
                    ExprKind::Member {
                        base: Some(base),
                        display: Rc::from(text.as_str()),
                        dot: true,
                        null_cond: false,
                        eval_name: None,
                        ty: None,
                        call_type: None,
                        name: None,
                        namespace: None,
                    },
                    line,
                )
            } else {
                let index = convert_expr(ctx, v.property_name.as_ref());
                Expr::at(ExprKind::Index { base, index }, line)
            }
        }
    } else {
        let name = convert_expr(ctx, v.property_name.as_ref());
        if is_valid_name(
            &v.property_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .map_or_else(
                    || {
                        let mut w =
                            crate::flash::helpers::graph_text_writer::GraphTextWriter::new();
                        v.property_name.append_to(&mut w, ctx.ld());
                        w.as_str().to_string()
                    },
                    |d| d.to_string_no_quotes(ctx.ld()),
                ),
            &[],
        ) {
            if let Some(d) = v
                .property_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
            {
                name_expr(&d.to_string_no_quotes(ctx.ld()), line)
            } else {
                name
            }
        } else {
            name
        }
    };
    Expr::at(ExprKind::Delete { target }, line)
}
