// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocalIns`
//! (behavior core; translate lands with
//! `GetLocalTypeIns` — see that module).

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::get_local_type_ins::GetLocalTypeIns;

/// GetLocalIns instruction behavior (Java `GetLocalIns`).
pub struct GetLocalIns;

impl InsBehavior for GetLocalIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        super::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
    }
}

impl GetLocalTypeIns for GetLocalIns {
    fn register_id(&self, ins: &Avm2Instruction) -> i32 {
        ins.operands.first().copied().unwrap_or(0)
    }
}
