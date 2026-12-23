//! Codegen: expression generation.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/statement.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: split for the layout gate; bodies unchanged.

use super::func::gen_function;
use super::ops::{
    gen_binary_op, gen_call, gen_init_array, gen_init_object, gen_new_expr, gen_unary_op,
};
use crate::codegen::access::VariableAccess;
use crate::codegen::builder::CodeBuilder;
use crate::codegen::context::ScriptContext;
use crate::hir::{ConstantKind, Expr, ExprKind, GetUrlMethod};
use crate::pcode::Action;

fn gen_ternary(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    condition: &Expr,
    yes: &Expr,
    no: &Expr,
) {
    let end_label = context.create_label();
    let yes_label = context.create_label();

    gen_expr(context, builder, condition, false);
    builder.action(Action::If(yes_label.clone()));
    gen_expr(context, builder, no, false);
    builder.action(Action::Jump(end_label.clone()));
    builder.mark_label(yes_label);
    gen_expr(context, builder, yes, false);
    builder.mark_label(end_label);

    // -1 because we'll have assumed the stack grew twice, but the player will skip one of the expressions
    builder.assume_stack_delta(-1);
}

#[expect(
    clippy::too_many_lines,
    reason = "upstream gen_expr exhaustive match over HIR expr kinds"
)]
#[expect(clippy::cast_sign_loss, reason = "frame number is masked to 16 bits")]
pub fn gen_expr(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    expr: &Expr,
    will_discard_result: bool,
) {
    let (_span, kind) = (expr.span, &expr.value);
    match kind {
        ExprKind::Constant(constant) => {
            VariableAccess::for_constant(context, builder, constant).get_value(builder);
        }
        ExprKind::Call { name, args } => gen_call(context, builder, name, args),
        ExprKind::New { name, args } => gen_new_expr(context, builder, name, args),
        ExprKind::BinaryOperator(op, left, right) => {
            gen_binary_op(context, builder, *op, left, right, will_discard_result);
        }
        ExprKind::UnaryOperator(op, operand) => {
            gen_unary_op(context, builder, *op, operand, will_discard_result);
        }
        ExprKind::Ternary { condition, yes, no } => {
            gen_ternary(context, builder, condition, yes, no);
        }
        ExprKind::InitObject(values) => gen_init_object(context, builder, values),
        ExprKind::InitArray(values) => gen_init_array(context, builder, values),
        ExprKind::Field(_, _) => {
            let access = VariableAccess::for_expr(context, builder, expr);
            access.get_value(builder);
        }
        ExprKind::NullConditional { base, name } => {
            // `base == null ? undefined : base.name` on the stack:
            // dup + loose-equal-to-null test guards the GetMember.
            let end_label = context.create_label();
            let null_label = context.create_label();
            gen_expr(context, builder, base, false);
            builder.action(Action::PushDuplicate);
            builder.push(crate::pcode::PushValue::Null);
            builder.action(Action::Equals2);
            builder.action(Action::If(null_label.clone()));
            gen_expr(context, builder, name, false);
            builder.action(Action::GetMember);
            builder.action(Action::Jump(end_label.clone()));
            builder.mark_label(null_label);
            builder.action(Action::Pop);
            builder.push(crate::pcode::PushValue::Undefined);
            builder.mark_label(end_label);
        }
        ExprKind::ApplyType { object, .. } => {
            // Type application has no AVM1 runtime effect.
            gen_expr(context, builder, object, false);
        }
        ExprKind::Descendants { object, name } => {
            // No E4X descendants axis in AVM1: plain member read.
            gen_expr(context, builder, object, false);
            gen_expr(context, builder, name, false);
            builder.action(Action::GetMember);
        }
        ExprKind::Filter { object, .. } => {
            // No E4X filter opcode in AVM1: the object passes through.
            gen_expr(context, builder, object, false);
        }
        ExprKind::TypeOf(expr) => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::TypeOf);
        }
        ExprKind::Delete(expr) => {
            VariableAccess::for_expr(context, builder, expr).delete(builder);
        }
        ExprKind::Void(_) => {}
        ExprKind::Function(function) => gen_function(context, builder, function, true),
        ExprKind::GetVariable(name) => {
            gen_expr(context, builder, name, false);
            builder.action(Action::GetVariable);
        }
        ExprKind::SetVariable(name, value) => {
            gen_expr(context, builder, name, false);
            gen_expr(context, builder, value, false);
            builder.action(Action::SetVariable);
        }
        ExprKind::CallFrame(frame) => {
            gen_expr(context, builder, frame, false);
            builder.action(Action::Call);
        }
        ExprKind::AsciiToChar(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::AsciiToChar);
        }
        ExprKind::MBAsciiToChar(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::MBAsciiToChar);
        }
        ExprKind::DuplicateMovieClip {
            source,
            target,
            depth,
        } => {
            gen_expr(context, builder, source, false);
            gen_expr(context, builder, target, false);
            builder.push(16384);
            gen_expr(context, builder, depth, false);
            builder.action(Action::Add2);
            builder.action(Action::CloneSprite);
        }
        ExprKind::GetTime => {
            builder.action(Action::GetTime);
        }
        ExprKind::GotoFrame(frame, play) => match &frame.value {
            ExprKind::Constant(ConstantKind::String(label)) => {
                builder.action(Action::GotoLabel(label.clone()));
                if *play {
                    builder.action(Action::Play);
                }
            }
            ExprKind::Constant(ConstantKind::Integer(frame_number)) => {
                let mut frame_number = *frame_number;
                if frame_number != 0 {
                    frame_number = frame_number.wrapping_sub(1);
                }
                builder.action(Action::GotoFrame((frame_number & 0xFFFF) as u16));
                if *play {
                    builder.action(Action::Play);
                }
            }
            _ => {
                gen_expr(context, builder, frame, false);
                builder.action(Action::GotoFrame2 {
                    scene_bias: 0,
                    play: *play,
                });
            }
        },
        ExprKind::GetUrl {
            target,
            url,
            load_variables,
            load_target,
            method,
        } => {
            gen_get_url(
                context,
                builder,
                target,
                url,
                *load_variables,
                *load_target,
                *method,
            );
        }
        ExprKind::CastToInteger(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::ToInteger);
        }
        ExprKind::CastToNumber(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::ToNumber);
        }
        ExprKind::CastToString(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::ToString);
        }
        ExprKind::CastToObject { class, object } => {
            gen_expr(context, builder, class, false);
            gen_expr(context, builder, object, false);
            builder.action(Action::CastOp);
        }
        ExprKind::StringLength(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::StringLength);
        }
        ExprKind::MBStringLength(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::MBStringLength);
        }
        ExprKind::CharToAscii(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::CharToAscii);
        }
        ExprKind::MBCharToAscii(value) => {
            gen_expr(context, builder, value, false);
            builder.action(Action::MBCharToAscii);
        }
        ExprKind::Substring {
            string,
            start,
            length,
        } => {
            gen_expr(context, builder, string, false);
            gen_expr(context, builder, start, false);
            gen_expr(context, builder, length, false);
            builder.action(Action::StringExtract);
        }
        ExprKind::MBSubstring {
            string,
            start,
            length,
        } => {
            gen_expr(context, builder, string, false);
            gen_expr(context, builder, start, false);
            gen_expr(context, builder, length, false);
            builder.action(Action::MBStringExtract);
        }
        ExprKind::NextFrame => builder.action(Action::NextFrame),
        ExprKind::PreviousFrame => builder.action(Action::PrevFrame),
        ExprKind::Play => builder.action(Action::Play),
        ExprKind::Stop => builder.action(Action::Stop),
        ExprKind::StartDrag {
            target,
            lock,
            constraints,
        } => {
            let stack_delta = if let Some((a, b, c, d)) = constraints {
                gen_expr(context, builder, a, false);
                gen_expr(context, builder, b, false);
                gen_expr(context, builder, c, false);
                gen_expr(context, builder, d, false);
                builder.push(1);
                -7
            } else {
                builder.push(0);
                -3
            };
            builder.push(i32::from(*lock));
            gen_expr(context, builder, target, false);
            builder.action_with_stack_delta(Action::StartDrag, stack_delta);
        }
        ExprKind::StopSounds => builder.action(Action::StopSounds),
        ExprKind::EndDrag => builder.action(Action::EndDrag),
        ExprKind::ToggleQuality => builder.action(Action::ToggleQuality),
        ExprKind::GetTargetPath(expr) => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::TargetPath);
        }
        ExprKind::Trace(expr) => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::Trace);
        }
        ExprKind::RemoveSprite(expr) => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::RemoveSprite);
        }
        ExprKind::GetRandomNumber(expr) => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::RandomNumber);
        }
        ExprKind::GetProperty(target, property) => {
            gen_expr(context, builder, target, false);
            builder.push(*property);
            builder.action(Action::GetProperty);
        }
        ExprKind::SetProperty(target, property, value) => {
            gen_expr(context, builder, target, false);
            builder.push(*property);
            gen_expr(context, builder, value, false);
            builder.action(Action::SetProperty);
        }
    }
}

fn gen_get_url(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    target: &Expr,
    url: &Expr,
    load_variables: bool,
    load_target: bool,
    method: GetUrlMethod,
) {
    // First we see if getUrl is viable - it requires constant values and no loading
    if !load_target
        && !load_variables
        && method == GetUrlMethod::None
        && let Expr {
            value: ExprKind::Constant(ConstantKind::String(url)),
            ..
        } = url
        && let Expr {
            value: ExprKind::Constant(ConstantKind::String(target)),
            ..
        } = target
    {
        builder.action(Action::GetUrl {
            url: url.clone(),
            target: target.clone(),
        });
        return;
    }

    // We can't use the "classic" getUrl, so let's use the stack
    gen_expr(context, builder, url, false);
    gen_expr(context, builder, target, false);
    builder.action(Action::GetUrl2 {
        load_variables,
        load_target,
        method: match method {
            GetUrlMethod::None => 0,
            GetUrlMethod::Get => 1,
            GetUrlMethod::Post => 2,
        },
    });
}
