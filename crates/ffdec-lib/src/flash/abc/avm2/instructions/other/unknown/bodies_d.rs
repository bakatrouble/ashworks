// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (verify_pass_ins, wb_ins) — FLEX-264 S5.
//! Each inline module is the former `other/unknown::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod verify_pass_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.VerifyPassIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// VerifyPassIns instruction behavior (Java `VerifyPassIns`).
    pub struct VerifyPassIns;

    impl InsBehavior for VerifyPassIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::VerifyPass,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::VerifyPass,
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
        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `VerifyPassIns.java:56` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `VerifyPassIns.java:61` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }
    }
}

pub mod wb_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.WbIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// WbIns instruction behavior (Java `WbIns`).
    pub struct WbIns;

    impl InsBehavior for WbIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Wb,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Wb,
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
        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `WbIns.java:56` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `WbIns.java:61` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }
    }
}
