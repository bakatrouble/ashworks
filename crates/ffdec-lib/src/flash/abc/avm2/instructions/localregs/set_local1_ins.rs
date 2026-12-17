// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.localregs.SetLocal1Ins`
//! (behavior core; translate lands with
//! `SetLocalTypeIns` — see that module).

use super::super::ins_behavior::{InsBehavior, InsTranslateCtx};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

use super::set_local_type_ins::SetLocalTypeIns;

/// SetLocal1Ins instruction behavior (Java `SetLocal1Ins`).
pub struct SetLocal1Ins;

impl InsBehavior for SetLocal1Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal1,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::SetLocal1,
            )
        })
    }

    fn translate(&self, ctx: &mut InsTranslateCtx) {
        super::set_local_type_ins::translate::translate_set_local(ctx, self.register_id(&ctx.ins));
    }
}

impl SetLocalTypeIns for SetLocal1Ins {
    fn register_id(&self, _ins: &Avm2Instruction) -> i32 {
        1
    }
}
