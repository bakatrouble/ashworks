// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (jump_ins, lookup_switch_ins) — FLEX-264 S5.
//! Each inline module is the former `jumps::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

pub mod jump_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.JumpIns.java`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::if_type_ins::IfTypeIns;
    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// Jump instruction behavior (Java `JumpIns`).
    pub struct JumpIns;

    impl InsBehavior for JumpIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Jump,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Jump,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.jump = Some(ins.get_param_as_long(constants, 0));
            Ok(true)
        }

        // Java translate/translateInverted bodies are empty
        // upstream (no-ops).
    }

    impl IfTypeIns for JumpIns {}
}

pub mod lookup_switch_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.jumps.LookupSwitchIns.java`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// LookupSwitch instruction behavior (Java
    /// `LookupSwitchIns`).
    pub struct LookupSwitchIns;

    impl InsBehavior for LookupSwitchIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::LookupSwitch,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::LookupSwitch,
                )
            })
        }

        // Java translate body is commented out upstream
        // (no-op); no execute override (default false).

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
