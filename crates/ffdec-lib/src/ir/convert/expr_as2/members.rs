// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 member/call conversion (split from `expr_as2/mod.rs`).

use super::{
    As2ClassMemberScope, CallFunctionActionItem, CallMethodActionItem, ConvertCtx,
    DirectValueActionItem, Expr, ExprKind, ExprRef, GetMemberActionItem, PushValue, Rc,
    SetMemberActionItem, convert_expr, direct_display, is_valid_name, name_expr, print_identifier,
};

pub(super) fn convert_member(
    ctx: &mut ConvertCtx<'_>,
    v: &GetMemberActionItem,
    line: i32,
) -> ExprRef {
    if As2ClassMemberScope::can_shorten(
        &**crate::graph::unit_arena::must_rc(v.object),
        &**crate::graph::unit_arena::must_rc(v.member_name),
        ctx.ld(),
    ) {
        let member_rc = crate::graph::unit_arena::must_rc(v.member_name);
        let direct = member_rc.as_any().downcast_ref::<DirectValueActionItem>();
        let text = direct
            .and_then(DirectValueActionItem::get_as_string)
            .unwrap_or_default();
        return name_expr(&text, line);
    }
    let base = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object));
    let member_rc = crate::graph::unit_arena::must_rc(v.member_name);
    let direct = member_rc.as_any().downcast_ref::<DirectValueActionItem>();
    if let Some(d) = direct
        && v.print_obfuscated_member_name
    {
        let inner = d.get_as_string().unwrap_or_default();
        return Expr::at(
            ExprKind::Member {
                base: Some(base),
                display: Rc::from(print_identifier(&inner).as_str()),
                dot: true,
                null_cond: false,
                eval_name: None,
                ty: None,
                call_type: None,
                name: None,
                namespace: None,
            },
            line,
        );
    }
    let bracket = match direct {
        None => true,
        Some(d) => {
            !d.is_string()
                || (!v.print_obfuscated_member_name && !is_valid_name(&direct_display(d, ctx), &[]))
        }
    };
    if bracket {
        let index = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.member_name));
        Expr::at(ExprKind::Index { base, index }, line)
    } else {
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
    }
}

pub(super) fn convert_set_member(
    ctx: &mut ConvertCtx<'_>,
    v: &SetMemberActionItem,
    line: i32,
) -> ExprRef {
    let target = if As2ClassMemberScope::can_shorten(
        &**crate::graph::unit_arena::must_rc(v.object),
        &**crate::graph::unit_arena::must_rc(v.object_name),
        ctx.ld(),
    ) {
        let text = crate::graph::unit_arena::must_rc(v.object_name)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .and_then(DirectValueActionItem::get_as_string)
            .unwrap_or_default();
        name_expr(&text, line)
    } else {
        let base = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object));
        let object_rc = crate::graph::unit_arena::must_rc(v.object_name);
        let direct = object_rc.as_any().downcast_ref::<DirectValueActionItem>();
        let bracket = match direct {
            None => true,
            Some(d) => !d.is_string() || !is_valid_name(&direct_display(d, ctx), &[]),
        };
        if bracket {
            let index = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.object_name));
            Expr::at(ExprKind::Index { base, index }, line)
        } else {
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
        }
    };
    let (value, compound) = if let Some(op) = &v.compound_operator {
        (
            v.compound_value
                .as_ref()
                .map(|x| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*x))),
            Some(Rc::from(op.as_str())),
        )
    } else {
        (Some(convert_expr(ctx, &**v.value())), None)
    };
    Expr::at(
        ExprKind::Assign {
            target,
            value,
            compound,
            ty: None,
            declared_ty: None,
            init_property: false,
        },
        line,
    )
}

pub(super) fn convert_call_function(
    ctx: &mut ConvertCtx<'_>,
    v: &CallFunctionActionItem,
    line: i32,
) -> ExprRef {
    let callee = if let Some(d) = crate::graph::unit_arena::must_rc(v.function_name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
    {
        let text = direct_display(d, ctx);
        if is_valid_name(&text, &[]) {
            name_expr(&text, line)
        } else {
            convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.function_name))
        }
    } else {
        convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.function_name))
    };
    let args = v
        .arguments
        .iter()
        .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
        .collect();
    Expr::at(
        ExprKind::Call {
            callee,
            args,
            receiver: None,
        },
        line,
    )
}

pub(super) fn convert_call_method(
    ctx: &mut ConvertCtx<'_>,
    v: &CallMethodActionItem,
    line: i32,
) -> ExprRef {
    let receiver = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.script_object));
    let args: Vec<ExprRef> = v
        .arguments
        .iter()
        .map(|a| convert_expr(ctx, &**crate::graph::unit_arena::must_rc(*a)))
        .collect();
    if let Some(d) = crate::graph::unit_arena::must_rc(v.method_name)
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
    {
        let blank = matches!(d.value, PushValue::Undefined)
            || matches!(&d.value, PushValue::Str(text) if text.is_empty());
        if blank {
            return Expr::at(
                ExprKind::Call {
                    callee: receiver,
                    args,
                    receiver: None,
                },
                line,
            );
        }
        if As2ClassMemberScope::can_shorten(
            &**crate::graph::unit_arena::must_rc(v.script_object),
            &**crate::graph::unit_arena::must_rc(v.method_name),
            ctx.ld(),
        ) {
            let text = direct_display(d, ctx);
            return Expr::at(
                ExprKind::Call {
                    callee: name_expr(&text, line),
                    args,
                    receiver: None,
                },
                line,
            );
        }
        let register_method = matches!(d.value, PushValue::Register(_));
        let text = direct_display(d, ctx);
        if !register_method && is_valid_name(&text, &[]) {
            return Expr::at(
                ExprKind::CallMethod {
                    receiver,
                    method: Rc::from(text.as_str()),
                    args,
                },
                line,
            );
        }
        let index = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.method_name));
        return Expr::at(
            ExprKind::Call {
                callee: Expr::at(
                    ExprKind::Index {
                        base: receiver,
                        index,
                    },
                    line,
                ),
                args,
                receiver: None,
            },
            line,
        );
    }
    let index = convert_expr(ctx, &**crate::graph::unit_arena::must_rc(v.method_name));
    Expr::at(
        ExprKind::Call {
            callee: Expr::at(
                ExprKind::Index {
                    base: receiver,
                    index,
                },
                line,
            ),
            args,
            receiver: None,
        },
        line,
    )
}
