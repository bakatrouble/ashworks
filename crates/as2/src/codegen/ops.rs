//! Codegen: operator/call/object generation helpers.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/statement.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: split for the layout gate; bodies unchanged.

use super::expr::gen_expr;
use crate::ast::Affix;
use crate::codegen::access::VariableAccess;
use crate::codegen::builder::CodeBuilder;
use crate::codegen::context::ScriptContext;
use crate::hir::{BinaryOperator, ConstantKind, Expr, ExprKind, UnaryOperator};
use crate::pcode::Action;

#[expect(
    clippy::cast_possible_truncation,
    reason = "field count fits AVM1 stack operands in practice (upstream)"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "field count fits AVM1 stack operands in practice (upstream)"
)]
pub(super) fn gen_init_object(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    values: &[(String, Expr)],
) {
    let num_fields = values.len() as i32;
    for (key, value) in values {
        let push_value = context.constants.add(key);
        builder.push(push_value);
        gen_expr(context, builder, value, false);
    }
    builder.push(num_fields);
    builder.action_with_stack_delta(Action::InitObject, -num_fields * 2);
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "value count fits AVM1 stack operands in practice (upstream)"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "value count fits AVM1 stack operands in practice (upstream)"
)]
pub(super) fn gen_init_array(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    values: &[Expr],
) {
    let num_values = values.len() as i32;
    for value in values.iter().rev() {
        gen_expr(context, builder, value, false);
    }
    builder.push(num_values);
    builder.action_with_stack_delta(Action::InitArray, -num_values);
}

pub(super) fn gen_unary_op(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    op: UnaryOperator,
    expr: &Expr,
    will_discard_result: bool,
) {
    let adjust_in_place =
        |context: &mut ScriptContext, builder: &mut CodeBuilder, action, affix| {
            if !will_discard_result && affix == Affix::Postfix {
                // Record the old value onto the stack
                VariableAccess::for_expr(context, builder, expr).get_value(builder);
            }

            // Keep the variable on the stack without retrieving its value
            let _ = VariableAccess::for_expr(context, builder, expr);

            let access = VariableAccess::for_expr(context, builder, expr);
            access.get_value(builder);
            builder.action(action);
            if !will_discard_result && affix == Affix::Prefix {
                access.get_and_set_value(builder);
            } else {
                access.set_value(builder);
            }
        };

    match op {
        UnaryOperator::Sub => match expr {
            Expr {
                value: ExprKind::Constant(ConstantKind::Integer(value)),
                ..
            } => {
                VariableAccess::for_constant(context, builder, &ConstantKind::Integer(-*value));
            }
            Expr {
                value: ExprKind::Constant(ConstantKind::Float(value)),
                ..
            } => {
                VariableAccess::for_constant(context, builder, &ConstantKind::Float(-*value));
            }
            _ => {
                VariableAccess::for_constant(context, builder, &ConstantKind::Integer(0));
                gen_expr(context, builder, expr, false);
                builder.action(Action::Subtract);
            }
        },
        UnaryOperator::Add => gen_expr(context, builder, expr, will_discard_result),
        UnaryOperator::BitNot => {
            gen_expr(context, builder, expr, false);
            builder.push(f64::from(u32::MAX));
            builder.action(Action::BitXor);
        }
        UnaryOperator::Increment(affix) => {
            adjust_in_place(context, builder, Action::Increment, affix);
        }
        UnaryOperator::Decrement(affix) => {
            adjust_in_place(context, builder, Action::Decrement, affix);
        }
        UnaryOperator::LogicalNot => {
            gen_expr(context, builder, expr, false);
            builder.action(Action::Not);
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "upstream gen_binary_op exhaustive operator match"
)]
pub(super) fn gen_binary_op(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    op: BinaryOperator,
    left: &Expr,
    right: &Expr,
    will_discard_result: bool, // if we can optimise slightly by not deliberately pushing the result onto the stack
) {
    let trivial = |context: &mut ScriptContext, builder: &mut CodeBuilder, action: Action| {
        gen_expr(context, builder, left, false);
        gen_expr(context, builder, right, false);
        builder.action(action);
    };
    let trivial_assign =
        |context: &mut ScriptContext, builder: &mut CodeBuilder, action: Action| {
            let access = VariableAccess::for_expr(context, builder, left);
            trivial(context, builder, action);
            if will_discard_result {
                access.set_value(builder);
            } else {
                access.get_and_set_value(builder);
            }
        };
    match op {
        BinaryOperator::Add => trivial(context, builder, Action::Add2),
        BinaryOperator::Assign => {
            let access = VariableAccess::for_expr(context, builder, left);
            gen_expr(context, builder, right, false);
            if will_discard_result {
                access.set_value(builder);
            } else {
                access.get_and_set_value(builder);
            }
        }
        BinaryOperator::AddAssign => trivial_assign(context, builder, Action::Add2),
        BinaryOperator::Sub => trivial(context, builder, Action::Subtract),
        BinaryOperator::SubAssign => trivial_assign(context, builder, Action::Subtract),
        BinaryOperator::Divide => trivial(context, builder, Action::Divide),
        BinaryOperator::DivideAssign => trivial_assign(context, builder, Action::Divide),
        BinaryOperator::Multiply => trivial(context, builder, Action::Multiply),
        BinaryOperator::MultiplyAssign => trivial_assign(context, builder, Action::Multiply),
        BinaryOperator::Modulo => trivial(context, builder, Action::Modulo),
        BinaryOperator::ModuloAssign => trivial_assign(context, builder, Action::Modulo),
        BinaryOperator::BitAnd => trivial(context, builder, Action::BitAnd),
        BinaryOperator::BitAndAssign => trivial_assign(context, builder, Action::BitAnd),
        BinaryOperator::BitOr => trivial(context, builder, Action::BitOr),
        BinaryOperator::BitOrAssign => trivial_assign(context, builder, Action::BitOr),
        BinaryOperator::BitXor => trivial(context, builder, Action::BitXor),
        BinaryOperator::BitXorAssign => trivial_assign(context, builder, Action::BitXor),
        BinaryOperator::BitShiftLeft => trivial(context, builder, Action::BitLShift),
        BinaryOperator::BitShiftLeftAssign => trivial_assign(context, builder, Action::BitLShift),
        BinaryOperator::BitShiftRight => trivial(context, builder, Action::BitRShift),
        BinaryOperator::BitShiftRightAssign => trivial_assign(context, builder, Action::BitRShift),
        BinaryOperator::BitShiftRightUnsigned => trivial(context, builder, Action::BitURShift),
        BinaryOperator::BitShiftRightUnsignedAssign => {
            trivial_assign(context, builder, Action::BitURShift);
        }
        BinaryOperator::Equal => trivial(context, builder, Action::Equals2),
        BinaryOperator::StrictEqual => trivial(context, builder, Action::StrictEquals),
        BinaryOperator::NotEqual => {
            trivial(context, builder, Action::Equals2);
            builder.action(Action::Not);
        }
        BinaryOperator::StrictNotEqual => {
            trivial(context, builder, Action::StrictEquals);
            builder.action(Action::Not);
        }
        BinaryOperator::LessThan => trivial(context, builder, Action::Less2),
        BinaryOperator::LessThanEqual => {
            trivial(context, builder, Action::Greater);
            builder.action(Action::Not);
        }
        BinaryOperator::GreaterThan => trivial(context, builder, Action::Greater),
        BinaryOperator::GreaterThanEqual => {
            trivial(context, builder, Action::Less2);
            builder.action(Action::Not);
        }
        BinaryOperator::LogicalAnd => {
            let end_label = context.create_label();
            gen_expr(context, builder, left, false);
            builder.action(Action::PushDuplicate);
            builder.action(Action::Not);
            builder.action(Action::If(end_label.clone()));
            builder.action(Action::Pop);
            gen_expr(context, builder, right, false);
            builder.mark_label(end_label);
        }
        BinaryOperator::LogicalOr => {
            let end_label = context.create_label();
            gen_expr(context, builder, left, false);
            builder.action(Action::PushDuplicate);
            builder.action(Action::If(end_label.clone()));
            builder.action(Action::Pop);
            gen_expr(context, builder, right, false);
            builder.mark_label(end_label);
        }
        BinaryOperator::InstanceOf | BinaryOperator::Is => {
            trivial(context, builder, Action::InstanceOf);
        }
        BinaryOperator::StringEqual => trivial(context, builder, Action::StringEquals),
        BinaryOperator::StringGreaterThan => trivial(context, builder, Action::StringGreater),
        BinaryOperator::StringGreaterThanEqual => {
            trivial(context, builder, Action::StringLess);
            builder.action(Action::Not);
        }
        BinaryOperator::StringLessThan => trivial(context, builder, Action::StringLess),
        BinaryOperator::StringLessThanEqual => {
            trivial(context, builder, Action::StringGreater);
            builder.action(Action::Not);
        }
        BinaryOperator::StringNotEqual => {
            trivial(context, builder, Action::StringEquals);
            builder.action(Action::Not);
        }
        BinaryOperator::BooleanAnd => trivial(context, builder, Action::And),
        BinaryOperator::BooleanOr => trivial(context, builder, Action::Or),
        BinaryOperator::StringAdd => trivial(context, builder, Action::StringAdd),
        BinaryOperator::As => {
            // Cast test with no AVM1 opcode: evaluate both sides
            // for effects, keep the left value.
            gen_expr(context, builder, left, false);
            gen_expr(context, builder, right, false);
            builder.action(Action::Pop);
        }
        BinaryOperator::In => {
            // No `in` opcode in AVM1 (for-in handles its own
            // enumeration): evaluate both sides, yield false.
            gen_expr(context, builder, left, false);
            builder.action(Action::Pop);
            gen_expr(context, builder, right, false);
            builder.action(Action::Pop);
            builder.push(false);
        }
        BinaryOperator::NullCoalesce => {
            let end_label = context.create_label();
            gen_expr(context, builder, left, false);
            builder.action(Action::PushDuplicate);
            builder.push(crate::pcode::PushValue::Null);
            builder.action(Action::Equals2);
            builder.action(Action::Not);
            builder.action(Action::If(end_label.clone()));
            builder.action(Action::Pop);
            gen_expr(context, builder, right, false);
            builder.mark_label(end_label);
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "argument count fits AVM1 stack operands in practice (upstream)"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "argument count fits AVM1 stack operands in practice (upstream)"
)]
pub(super) fn gen_call(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    name: &Expr,
    args: &[Expr],
) {
    for arg in args.iter().rev() {
        gen_expr(context, builder, arg, false);
    }
    let num_args = args.len() as i32;
    builder.push(num_args);
    VariableAccess::for_expr(context, builder, name).call(builder, num_args);
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "argument count fits AVM1 stack operands in practice (upstream)"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "argument count fits AVM1 stack operands in practice (upstream)"
)]
pub(super) fn gen_new_expr(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    name: &Expr,
    args: &[Expr],
) {
    for arg in args.iter().rev() {
        gen_expr(context, builder, arg, false);
    }
    let num_args = args.len() as i32;
    builder.push(num_args);
    let access = VariableAccess::for_expr(context, builder, name);
    access.emit_new_action(builder, num_args);
}
