// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocalIns`
//! (behavior core; translate lands with
//! `SetLocalTypeIns` — see that module).

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::set_local_type_ins::SetLocalTypeIns;

/// SetLocalIns instruction behavior (Java `SetLocalIns`).
pub struct SetLocalIns;

impl InsBehavior for SetLocalIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        super::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
    }
}

impl SetLocalTypeIns for SetLocalIns {
    fn register_id(&self, ins: &Avm2Instruction) -> i32 {
        ins.operands.first().copied().unwrap_or(0)
    }
}
