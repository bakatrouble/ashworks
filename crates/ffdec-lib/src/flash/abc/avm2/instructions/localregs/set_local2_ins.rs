// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal2Ins`
//! (behavior core; translate lands with
//! `SetLocalTypeIns` — see that module).

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::set_local_type_ins::SetLocalTypeIns;

/// SetLocal2Ins instruction behavior (Java `SetLocal2Ins`).
pub struct SetLocal2Ins;

impl InsBehavior for SetLocal2Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal2,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal2,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        super::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
    }
}

impl SetLocalTypeIns for SetLocal2Ins {
    fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
        2
    }
}
