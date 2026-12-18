// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.GetScopeObjectIns.java`.
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;

use crate::graph::graph_target_item::GraphTargetItem;

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};

/// GetScopeObject instruction behavior (Java
/// `GetScopeObjectIns`).
pub struct GetScopeObjectIns;

impl InsBehavior for GetScopeObjectIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetScopeObject,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        let index = ctx.operand(0);
        // Java `localScopeStack.get(index)`
        // (GetScopeObjectIns.java) throws
        // IndexOutOfBoundsException for an out-of-range
        // index, aborting the whole body in FFDec. The
        // port degrades to an undefined item instead:
        // malformed/obfuscated bytecode whose recorded
        // scope depth disagrees with the graph walk (the
        // FLEX-245 corpus cluster) then still renders
        // the body, with this operand as `undefined`.
        let item: Box<dyn GraphTargetItem> = ctx
            .local_scope_stack
            .items()
            .get(usize::try_from(index).unwrap_or(usize::MAX))
            .map_or_else(
                || -> Box<dyn GraphTargetItem> {
                    Box::new(UndefinedAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                    ))
                },
                |item| item.clone_box(),
            );
        ctx.stack.push(item);
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        1
    }
}
