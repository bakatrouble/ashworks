//! Codegen: function and try/catch generation.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/statement.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split for the layout gate; bodies unchanged.

use super::stmt::gen_statements;
use crate::codegen::builder::CodeBuilder;
use crate::codegen::context::ScriptContext;
use crate::hir::{Function, TryCatch};
use crate::pcode::{Action, CatchTarget, FunctionParam, PushValue};

pub(super) fn gen_try_catch(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    try_catch: &TryCatch,
) {
    let mut end_label: Option<String> = Some(context.create_label());
    let mut try_builder = CodeBuilder::new();
    gen_statements(context, &mut try_builder, &try_catch.try_body);
    if let Some(end) = &end_label {
        try_builder.action(Action::Jump(end.clone()));
    }
    let try_body = try_builder.into_actions();

    let catch_body = if try_catch.typed_catches.is_empty() && try_catch.catch_all.is_none() {
        // Nothing to do
        None
    } else if let Some(catch_all) = &try_catch.catch_all
        && try_catch.typed_catches.is_empty()
    {
        // A single catch-all block
        let mut catch_builder = CodeBuilder::new();
        gen_statements(context, &mut catch_builder, &catch_all.body);
        let catch_body = catch_builder.into_actions();
        Some((
            CatchTarget::Variable(catch_all.name.value.clone()),
            catch_body,
        ))
    } else {
        // Any number of typed catch blocks, with an optional catch-all block at the end
        let mut catch_builder = CodeBuilder::new();
        let catch_target = CatchTarget::Register(0);
        let mut first = true;

        for (type_name, catch) in &try_catch.typed_catches {
            let next_label = context.create_label();
            if !first {
                catch_builder.action(Action::Pop);
            }
            first = false;
            catch_builder.push(type_name.value.clone());
            catch_builder.action(Action::GetVariable);
            catch_builder.push(PushValue::Register(0));
            catch_builder.action(Action::CastOp);
            catch_builder.action(Action::PushDuplicate);
            catch_builder.push(PushValue::Null);
            catch_builder.action(Action::Equals2);
            catch_builder.action(Action::If(next_label.clone()));
            catch_builder.push(catch.name.value.clone());
            catch_builder.action(Action::StackSwap);
            catch_builder.action(Action::DefineLocal);
            gen_statements(context, &mut catch_builder, &catch.body);
            if let Some(end) = &end_label {
                catch_builder.action(Action::Jump(end.clone()));
            }
            catch_builder.mark_label(next_label);
        }

        if let Some(catch) = &try_catch.catch_all {
            catch_builder.action(Action::Pop);
            catch_builder.push(PushValue::Register(0));
            catch_builder.push(catch.name.value.clone());
            catch_builder.action(Action::StackSwap);
            catch_builder.action(Action::DefineLocal);
            gen_statements(context, &mut catch_builder, &catch.body);
        } else {
            catch_builder.action(Action::Pop);
            catch_builder.push(PushValue::Register(0));
            catch_builder.action(Action::Throw);
        }

        let catch_body = catch_builder.into_actions();
        Some((catch_target, catch_body))
    };

    let finally_body = if try_catch.finally.is_empty() {
        None
    } else {
        let mut finally_builder = CodeBuilder::new();
        if let Some(end_label) = end_label.take() {
            finally_builder.mark_label(end_label);
        }
        gen_statements(context, &mut finally_builder, &try_catch.finally);
        let finally_body = finally_builder.into_actions();
        Some(finally_body)
    };

    builder.action(Action::Try {
        try_body,
        catch_body,
        finally_body,
    });
    if let Some(end_label) = end_label.take() {
        builder.mark_label(end_label);
    }
}

pub(crate) fn gen_function(
    context: &mut ScriptContext,
    builder: &mut CodeBuilder,
    function: &Function,
    with_name: bool,
) {
    let mut fun_builder = CodeBuilder::new();
    let old_break = context.set_break_label(None);
    let old_continue = context.set_continue_label(None);
    gen_statements(context, &mut fun_builder, &function.body);
    let actions = fun_builder.into_actions();
    let name = if with_name {
        function.signature.name.clone().map(|s| s.value)
    } else {
        None
    };
    if function.register_count <= 1 {
        builder.action(Action::DefineFunction {
            name: name.unwrap_or_default(),
            params: function
                .signature
                .args
                .iter()
                .map(|arg| arg.name.clone())
                .collect(),
            actions,
        });
    } else {
        builder.action(Action::DefineFunction2 {
            name: name.unwrap_or_default(),
            params: function
                .signature
                .args
                .iter()
                .map(|arg| FunctionParam {
                    name: arg.name.clone(),
                    register: arg.register.unwrap_or(0),
                })
                .collect(),
            actions,
            register_count: function.register_count,
            preload_this: function.preload_this,
            suppress_this: function.suppress_this,
            preload_arguments: function.preload_arguments,
            suppress_arguments: function.suppress_arguments,
            preload_super: function.preload_super,
            suppress_super: function.suppress_super,
            preload_root: function.preload_root,
            preload_parent: function.preload_parent,
            preload_global: function.preload_global,
        });
    }
    context.set_break_label(old_break);
    context.set_continue_label(old_continue);
}
