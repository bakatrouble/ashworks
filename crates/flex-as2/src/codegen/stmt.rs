//! Codegen: statement generation.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/statement.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split by function groups for the 400-line layout gate; `DoWhile` arm added (FLEX-324).

use crate::codegen::access::VariableAccess;
use crate::codegen::builder::CodeBuilder;
use crate::codegen::context::ScriptContext;
use crate::codegen::control::{gen_switch, gen_tell_target, gen_wait_for_frame, gen_with};
use crate::codegen::expr::gen_expr;
use crate::codegen::func::gen_try_catch;
use crate::hir::{
    Declaration, EnumeratorTarget, Expr, ExprKind, ForCondition, Function, FunctionSignature,
    StatementKind,
};
use crate::pcode::{Action, PushValue};

pub(crate) fn gen_statements(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    statements: &[StatementKind],
) {
    let mut hoisted = vec![];
    let mut regular = vec![];
    for statement in statements {
        if matches!(
            statement,
            StatementKind::Expr(Expr {
                value: ExprKind::Function(func),
                ..
            }) if matches!(func.as_ref(), Function {
                    signature: FunctionSignature { name: Some(_), .. },
                    ..
                })
        ) {
            hoisted.push(statement);
        } else {
            regular.push(statement);
        }
    }
    for statement in hoisted {
        gen_statement(context, builder, statement);
    }
    for statement in regular {
        gen_statement(context, builder, statement);
    }
}

pub(crate) fn gen_statement(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    statement: &StatementKind,
) {
    match statement {
        StatementKind::Declare(declaration) => {
            gen_declaration(context, builder, declaration);
        }
        StatementKind::Return(exprs) => {
            for expr in exprs {
                gen_expr(context, builder, expr, false);
            }
            if exprs.is_empty() {
                builder.push(PushValue::Undefined);
            }
            builder.action(Action::Return);
        }
        StatementKind::Throw(exprs) => {
            for expr in exprs {
                gen_expr(context, builder, expr, false);
            }
            if exprs.is_empty() {
                builder.push(PushValue::Undefined);
            }
            builder.action(Action::Throw);
        }
        StatementKind::Expr(expr) => {
            let stack_size = builder.stack_size();
            gen_expr(context, builder, expr, true);
            builder.truncate_stack(stack_size);
        }
        StatementKind::Block(statements) => {
            let stack_size = builder.stack_size();
            gen_statements(context, builder, statements);
            builder.truncate_stack(stack_size);
        }
        StatementKind::ForIn { condition, body } => gen_for_loop(context, builder, condition, body),
        StatementKind::If { condition, yes, no } => {
            gen_if(context, builder, condition, yes, no.as_deref());
        }
        StatementKind::Break => {
            if let Some(label) = context.break_label() {
                builder.action(Action::Jump(label));
            }
        }
        StatementKind::Continue => {
            if let Some(label) = context.continue_label() {
                builder.action(Action::Jump(label));
            }
        }
        StatementKind::Try(try_catch) => {
            gen_try_catch(context, builder, try_catch);
        }
        StatementKind::WaitForFrame {
            frame,
            scene: _, // Scene is effectively not a concept in a standalone compiler, Flash ignores whatever expr is here if it's not a recognised scene name
            if_loaded,
        } => gen_wait_for_frame(context, builder, frame, if_loaded),
        StatementKind::TellTarget { target, body } => {
            gen_tell_target(context, builder, target, body);
        }
        StatementKind::While { condition, body } => {
            gen_while_loop(context, builder, condition, body);
        }
        StatementKind::DoWhile { condition, body } => {
            gen_do_while_loop(context, builder, condition, body);
        }
        StatementKind::InlinePCode(_) => {
            // FLEX-324: the `.pcode` text format is not ported
            // (internal Action IR only). `Program::compile`
            // rejects programs containing inline pcode with a
            // diagnostic before codegen runs, so this arm is
            // unreachable through the public API.
        }
        StatementKind::With { target, body } => gen_with(context, builder, target, body),
        StatementKind::Switch { target, elements } => {
            gen_switch(context, builder, target, elements);
        }
    }
}

fn gen_while_loop(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    condition: &Expr,
    body: &StatementKind,
) {
    let start = context.create_label();
    let end = context.create_label();
    let old_break = context.set_break_label(Some(end.clone()));
    let old_continue = context.set_continue_label(Some(start.clone()));

    builder.mark_label(start.clone());
    gen_expr(context, builder, condition, false);
    builder.action(Action::Not);
    builder.action(Action::If(end.clone()));
    gen_statement(context, builder, body);

    builder.action(Action::Jump(start));
    builder.mark_label(end);
    context.set_break_label(old_break);
    context.set_continue_label(old_continue);
}

/// `do body while (condition);` (FLEX-324 addition): body
/// first, condition at the bottom; `continue` targets the
/// condition, `break` jumps past the loop.
fn gen_do_while_loop(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    condition: &Expr,
    body: &StatementKind,
) {
    let start = context.create_label();
    let cond = context.create_label();
    let end = context.create_label();
    let old_break = context.set_break_label(Some(end.clone()));
    let old_continue = context.set_continue_label(Some(cond.clone()));

    builder.mark_label(start.clone());
    gen_statement(context, builder, body);
    builder.mark_label(cond);
    gen_expr(context, builder, condition, false);
    builder.action(Action::If(start));
    builder.mark_label(end);
    context.set_break_label(old_break);
    context.set_continue_label(old_continue);
}

fn gen_for_loop(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    condition: &ForCondition,
    body: &StatementKind,
) {
    let start_stack_size = builder.stack_size();
    let end_label = context.create_label();
    let continue_label = context.create_label();
    let old_break = context.set_break_label(Some(end_label.clone()));
    let old_continue = context.set_continue_label(Some(continue_label.clone()));

    match condition {
        ForCondition::Enumerate { target, object } => {
            gen_expr(context, builder, object, false);
            builder.action(Action::Enumerate2);
            builder.mark_label(continue_label.clone());
            builder.action(Action::StoreRegister(0));
            builder.push(PushValue::Null);
            builder.action(Action::Equals2);
            builder.action(Action::If(end_label.clone()));

            match target {
                EnumeratorTarget::Variable { name, declare } => {
                    if *declare {
                        let value = context.constants.add(name);
                        builder.push(value);
                        builder.push(PushValue::Register(0));
                        builder.action(Action::DefineLocal);
                    } else {
                        let access = VariableAccess::for_identifier(context, builder, name);
                        builder.push(PushValue::Register(0));
                        access.set_value(builder);
                    }
                }
                EnumeratorTarget::Register(register) => {
                    builder.push(PushValue::Register(0));
                    builder.action(Action::StoreRegister(*register));
                    builder.action(Action::Pop);
                }
            }

            gen_statement(context, builder, body);
            builder.action(Action::Jump(continue_label));
        }
        ForCondition::Classic {
            initialize,
            condition,
            update,
        } => {
            if let Some(initialize) = initialize {
                gen_statement(context, builder, initialize);
            }
            let start_label = context.create_label();
            builder.mark_label(start_label.clone());
            if !condition.is_empty() {
                let last_cond = condition.len() - 1;
                for (i, expr) in condition.iter().enumerate() {
                    let stack_size = builder.stack_size();
                    gen_expr(context, builder, expr, i != last_cond);
                    if i != last_cond {
                        builder.truncate_stack(stack_size);
                    }
                }
                builder.action(Action::Not);
                builder.action(Action::If(end_label.clone()));
            }
            gen_statement(context, builder, body);
            builder.mark_label(continue_label.clone());
            for expr in update {
                let stack_size = builder.stack_size();
                gen_expr(context, builder, expr, true);
                builder.truncate_stack(stack_size);
            }
            builder.action(Action::Jump(start_label));
        }
    }

    builder.truncate_stack(start_stack_size);
    builder.mark_label(end_label);
    context.set_break_label(old_break);
    context.set_continue_label(old_continue);
}

fn gen_if(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    condition: &Expr,
    yes: &StatementKind,
    no: Option<&StatementKind>,
) {
    let end_label = context.create_label();
    gen_expr(context, builder, condition, false);
    builder.action(Action::Not);

    if let Some(no) = no {
        let no_label = context.create_label();
        builder.action(Action::If(no_label.clone()));
        gen_statement(context, builder, yes);
        builder.action(Action::Jump(end_label.clone()));
        builder.mark_label(no_label);
        gen_statement(context, builder, no);
    } else {
        builder.action(Action::If(end_label.clone()));
        gen_statement(context, builder, yes);
    }

    builder.mark_label(end_label);
}

fn gen_declaration(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    declaration: &Declaration,
) {
    let value = context.constants.add(&declaration.name);
    builder.push(value);
    if let Some(value) = &declaration.value {
        gen_expr(context, builder, value, false);
        builder.action(Action::DefineLocal);
    } else {
        builder.action(Action::DefineLocal2);
    }
}
