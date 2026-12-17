// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.floatsupport.Sf32x4Ins.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::InsBehavior;
use super::super::super::ins_behavior::executing_helpers::verify_no_flash_player;

/// Sf32x4 instruction behavior (Java `Sf32x4Ins`).
pub struct Sf32x4Ins;

impl InsBehavior for Sf32x4Ins {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::Sf32x4,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::Sf32x4,
            )
        })
    }
    fn verify(
        &self,
        lda: &LocalDataArea,
        constants: &Avm2ConstantPool,
        ins: &Avm2Instruction,
    ) -> Result<(), Avm2VerifyErrorException> {
        verify_no_flash_player(&self.definition(), lda, constants, ins)
    }

    // Java: verify override only (no translate/execute/
    // stack-count overrides).
}
