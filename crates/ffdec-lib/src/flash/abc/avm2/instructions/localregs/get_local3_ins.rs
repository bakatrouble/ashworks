// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.GetLocal3Ins`
//! (behavior core; translate lands with
//! `GetLocalTypeIns` — see that module).

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::get_local_type_ins::GetLocalTypeIns;

/// GetLocal3Ins instruction behavior (Java `GetLocal3Ins`).
pub struct GetLocal3Ins;

impl InsBehavior for GetLocal3Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal3,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::GetLocal3,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        super::get_local_type_ins::translate::translate_get_local(ctx, self.register_id(&ctx.ins));
    }
}

impl GetLocalTypeIns for GetLocal3Ins {
    fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
        3
    }
}
