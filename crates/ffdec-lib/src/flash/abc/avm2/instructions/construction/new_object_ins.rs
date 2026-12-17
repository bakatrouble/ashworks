// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.construction.NewObjectIns`.

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

use crate::flash::abc::avm2::model::name_value_pair::NameValuePair;
use crate::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::graph::model::pop_item::PopItem;

/// NewObject instruction behavior (Java `NewObjectIns`).
pub struct NewObjectIns;

impl InsBehavior for NewObjectIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::NewObject,
            )
        })
    }

    // Java execute pushes ObjectType.EMPTY_OBJECT when
    // argCount == 0 (outside the port's primitive ECMA
    // domain) and returns false otherwise; the trait
    // default (false) ports the reachable behavior.

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let arg_count = ctx.operand(0);
        let mut args: Vec<NameValuePair> = Vec::new();
        for _ in 0..arg_count.max(0) {
            // No PopItems in this loop (upstream comment).
            let value = ctx.pop_required();
            if value.as_any().downcast_ref::<PopItem>().is_some() {
                let ins_rc = ctx.ins_rc();
                let line = ctx.line_start_instruction.clone();
                ctx.stack
                    .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                return;
            }
            let name = ctx.pop_required();
            if value.as_any().downcast_ref::<PopItem>().is_some() {
                // Upstream re-checks `value` (not `name`)
                // here -- preserved as written (dead).
                let ins_rc = ctx.ins_rc();
                let line = ctx.line_start_instruction.clone();
                ctx.stack
                    .push(Box::new(NullAvm2Item::new(Some(ins_rc), line)));
                return;
            }
            args.insert(0, NameValuePair::new(name, Some(value)));
        }
        ctx.stack.push(Box::new(NewObjectAvm2Item::new(
            Some(ctx.ins_rc()),
            ctx.line_start_instruction.clone(),
            args,
        )));
    }

    fn stack_pop_count(&self, ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        ins.operands.first().copied().unwrap_or(0) * 2
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
