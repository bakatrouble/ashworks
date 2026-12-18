// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (del_descendants_ins, delete_property_late_ins, double_to_atom_ins, find_prop_global_ins, find_prop_global_strict_ins, get_property_late_ins, invalid_ins) — FLEX-264 S5.
//! Each inline module is the former `other/unknown::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod del_descendants_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.DelDescendantsIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// DelDescendantsIns instruction behavior (Java `DelDescendantsIns`).
    pub struct DelDescendantsIns;

    impl InsBehavior for DelDescendantsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DelDescendants,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DelDescendants,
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
            // Java `DelDescendantsIns.java:56` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `DelDescendantsIns.java:61` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }
    }
}

pub mod delete_property_late_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.DeletePropertyLateIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// DeletePropertyLateIns instruction behavior (Java `DeletePropertyLateIns`).
    pub struct DeletePropertyLateIns;

    impl InsBehavior for DeletePropertyLateIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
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
        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `DeletePropertyLateIns.java:55` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `DeletePropertyLateIns.java:60` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }
    }
}

pub mod double_to_atom_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.DoubleToAtomIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// DoubleToAtomIns instruction behavior (Java `DoubleToAtomIns`).
    pub struct DoubleToAtomIns;

    impl InsBehavior for DoubleToAtomIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DoubleToAtom,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DoubleToAtom,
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
            // Java `DoubleToAtomIns.java:56` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `DoubleToAtomIns.java:61` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }
    }
}

pub mod find_prop_global_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.FindPropGlobalIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// FindPropGlobalIns instruction behavior (Java `FindPropGlobalIns`).
    pub struct FindPropGlobalIns;

    impl InsBehavior for FindPropGlobalIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::FindPropGlobal,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::FindPropGlobal,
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
            // Java `FindPropGlobalIns.java:58` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `FindPropGlobalIns.java:63` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }

        // Not dispatched: this opcode's instruction-set
        // slot belongs to another class (commented out in
        // the upstream table or losing the preference
        // rules); the file is ported for census parity.
    }
}

pub mod find_prop_global_strict_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.FindPropGlobalStrictIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// FindPropGlobalStrictIns instruction behavior (Java `FindPropGlobalStrictIns`).
    pub struct FindPropGlobalStrictIns;

    impl InsBehavior for FindPropGlobalStrictIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(0x5B)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(0x5B))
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
            // Java `FindPropGlobalStrictIns.java:58` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `FindPropGlobalStrictIns.java:63` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }

        // Not dispatched: this opcode's instruction-set
        // slot belongs to another class (commented out in
        // the upstream table or losing the preference
        // rules); the file is ported for census parity.
    }
}

pub mod get_property_late_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.GetPropertyLateIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// GetPropertyLateIns instruction behavior (Java `GetPropertyLateIns`).
    pub struct GetPropertyLateIns;

    impl InsBehavior for GetPropertyLateIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(0x67)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(0x67))
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `GetPropertyLateIns.java:44` throws UnsupportedOperationException
            // (UNKNOWN_STACK); neutral 0 keeps one undocumented opcode
            // from aborting the whole body (FLEX-246).
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            // Java `GetPropertyLateIns.java:49` throws UnsupportedOperationException
            // (UNKNOWN_STACK); see `stack_pop_count` (FLEX-246).
            0
        }

        // Not dispatched: this opcode's instruction-set
        // slot belongs to another class (commented out in
        // the upstream table or losing the preference
        // rules); the file is ported for census parity.
    }
}

pub mod invalid_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.unknown.InvalidIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// InvalidIns instruction behavior (Java `InvalidIns`).
    pub struct InvalidIns;

    impl InsBehavior for InvalidIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Invalid,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Invalid,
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
    }
}
