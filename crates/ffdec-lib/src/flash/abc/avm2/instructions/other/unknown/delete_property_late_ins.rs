// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.DeletePropertyLateIns.java`.
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;

use super::super::super::ins_behavior::InsBehavior;
use super::super::super::ins_behavior::executing_helpers::verify_no_flash_player;

/// DeletePropertyLateIns instruction behavior (Java `DeletePropertyLateIns`).
pub struct DeletePropertyLateIns;

impl InsBehavior for DeletePropertyLateIns {
    fn definition(&self) -> InstructionDefinition {
        super::super::super::instruction_set_at(
            crate::flash::abc::avm2::instructions::avm2_instructions::DeletePropertyLate,
        )
        .cloned()
        .unwrap_or_else(|| {
            InstructionDefinition::unknown(
                crate::flash::abc::avm2::instructions::avm2_instructions::DeletePropertyLate,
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
    fn stack_pop_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        // Java `DeletePropertyLateIns.java:55` throws UnsupportedOperationException
        // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
        // from aborting the whole body (FLEX-246).
        0
    }

    fn stack_push_count(&self, _ins: &Avm2Instruction, _abc: Option<&abc::structured::Abc>) -> i32 {
        // Java `DeletePropertyLateIns.java:60` throws UnsupportedOperationException
        // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
        0
    }
}
