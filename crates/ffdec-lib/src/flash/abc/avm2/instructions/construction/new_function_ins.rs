// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewFunctionIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use std::rc::Rc;

use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::graph::scope_stack::ScopeStack;

/// NewFunction instruction behavior (Java
/// `NewFunctionIns`).
pub struct NewFunctionIns;

impl InsBehavior for NewFunctionIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewFunction,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewFunction,
            )
        })
    }

    #[allow(
        clippy::expect_used,
        reason = "Java requires localData.abc for the function item"
    )]
    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let method_index = ctx.operand(0);
        // Java: new ScopeStack with scopeStack then
        // localScopeStack items added (shared there;
        // cloned here -- documented clone deviation).
        let mut new_scope_stack = ScopeStack::allowing_empty();
        for item in ctx.scope_stack.items() {
            new_scope_stack.push(item.clone_box());
        }
        for item in ctx.local_scope_stack.items() {
            new_scope_stack.push(item.clone_box());
        }
        let abc = ctx
            .local_data
            .abc
            .clone()
            .expect("newfunction requires abc in local data");
        ctx.stack.push(Box::new(NewFunctionAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            String::new(),
            ctx.path.to_string(),
            false,
            ctx.local_data.script_index,
            ctx.local_data.class_index,
            abc,
            method_index,
            Some(Rc::new(new_scope_stack)),
        )));
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
