//! Codegen: tellTarget/switch/with/ifFrameLoaded statements.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/statement.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split for the layout gate; bodies unchanged.

use super::expr::gen_expr;
use super::stmt::gen_statement;
use crate::codegen::builder::CodeBuilder;
use crate::codegen::context::ScriptContext;
use crate::hir::{ConstantKind, Expr, ExprKind, StatementKind, SwitchElement};
use crate::pcode::Action;
use crate::pcode::PushValue;

pub(super) fn gen_tell_target(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    target: &Expr,
    body: &StatementKind,
) {
    let was_in_tell_target = context.is_in_tell_target();
    if was_in_tell_target {
        builder.push(""); // current target path
        builder.push(11); // _target
        builder.action(Action::GetProperty);
    }

    if let ExprKind::Constant(ConstantKind::String(name)) = &target.value {
        builder.action(Action::SetTarget(name.clone()));
    } else {
        gen_expr(context, builder, target, false);
        builder.action(Action::SetTarget2);
    }
    context.set_is_in_tell_target(true);
    gen_statement(context, builder, body);
    context.set_is_in_tell_target(was_in_tell_target);

    builder.action(Action::SetTarget(String::new()));
    if was_in_tell_target {
        builder.action(Action::SetTarget2);
    }
}

pub(super) fn gen_switch(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    target: &Expr,
    elements: &[SwitchElement],
) {
    let break_label = context.create_label();
    let mut conditionals = vec![];
    let mut default_label = break_label.clone();

    // First, generate labels and conditionals
    for element in elements {
        match element {
            SwitchElement::Case(value) => {
                conditionals.push((context.create_label(), value));
            }
            SwitchElement::Default => {
                default_label = context.create_label();
            }
            SwitchElement::Statement(_) => {}
        }
    }
    if conditionals.is_empty() && default_label == break_label {
        // Nothing found, no code to generate
        return;
    }
    if !conditionals.is_empty() {
        gen_expr(context, builder, target, false);
        builder.action(Action::StoreRegister(0));
        for (i, (label, value)) in conditionals.iter().enumerate() {
            if i > 0 {
                builder.push(PushValue::Register(0));
            }
            gen_expr(context, builder, value, false);
            builder.action(Action::StrictEquals);
            builder.action(Action::If(label.clone()));
        }
    }
    builder.action(Action::Jump(default_label.clone()));

    // Then the body of each case
    let mut i = 0;
    let mut has_case = false;
    let old_break_label = context.set_break_label(Some(break_label.clone()));
    for element in elements {
        match element {
            SwitchElement::Case(_) => {
                builder.mark_label(conditionals[i].0.clone());
                i += 1;
                has_case = true;
            }
            SwitchElement::Default => {
                builder.mark_label(default_label.clone());
                has_case = true;
            }
            SwitchElement::Statement(statement) => {
                if has_case {
                    gen_statement(context, builder, statement);
                }
            }
        }
    }

    context.set_break_label(old_break_label);
    builder.mark_label(break_label);
}

pub(super) fn gen_with(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    target: &Expr,
    body: &StatementKind,
) {
    let could_use_special_properties = context.can_use_special_properties();
    let mut sub_builder = CodeBuilder::new();
    context.set_can_use_special_properties(false);
    gen_statement(context, &mut sub_builder, body);
    context.set_can_use_special_properties(could_use_special_properties);
    let actions = sub_builder.into_actions();

    gen_expr(context, builder, target, false);
    builder.action(Action::With(actions));
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "frame/skip counts are masked or action-count bounded (upstream)"
)]
#[expect(clippy::cast_sign_loss, reason = "frame number is masked to 16 bits")]
pub(super) fn gen_wait_for_frame(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    frame: &Expr,
    if_loaded: &StatementKind,
) {
    let mut sub_builder = CodeBuilder::new();
    gen_statement(context, &mut sub_builder, if_loaded);
    let actions = sub_builder.into_actions();
    let num_actions = actions.actions().len();

    if let ExprKind::Constant(ConstantKind::Integer(frame)) = frame.value {
        let mut frame_number = frame;
        if frame_number != 0 {
            frame_number = frame_number.wrapping_sub(1);
        }
        builder.action(Action::WaitForFrame {
            frame: (frame_number & 0xFFFF) as u16,
            skip_count: num_actions as u8,
        });
    } else {
        gen_expr(context, builder, frame, false);
        builder.action(Action::WaitForFrame2 {
            skip_count: num_actions as u8,
        });
    }

    builder.append(actions);
}
