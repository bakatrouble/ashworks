// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (push_float_ins, sf32x4_ins, un_plus_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod push_float_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.floatsupport.PushFloatIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::float_value_avm2_item::FloatValueAvm2Item;

    /// PushFloatIns instruction behavior (Java `PushFloatIns`).
    pub struct PushFloatIns;

    impl InsBehavior for PushFloatIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushFloat,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushFloat,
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

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Float4 values have no port EcmaValue variant;
            // the first lane is carried (documented
            // stand-in). Pool float sections are documented
            // zero stand-ins in the adapter.
            lda.operand_stack
                .push(crate::flash::EcmaValue::Number(f64::from(
                    constants.get_float(ins.operands.first().copied().unwrap_or(0)),
                )));
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            0
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx
                .local_data
                .constants_avm2
                .as_ref()
                .map_or_else(default_pool_value, |constants| {
                    constants.get_float(ctx.operand(0))
                });
            ctx.stack
                .push(crate::graph::item_arena::alloc_current(Box::new(
                    FloatValueAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        value,
                    ),
                )));
        }
    }

    fn default_pool_value() -> f32 {
        0.0
    }
}

pub mod sf32x4_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.floatsupport.Sf32x4Ins.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::verify_no_flash_player;

    /// Sf32x4 instruction behavior (Java `Sf32x4Ins`).
    pub struct Sf32x4Ins;

    impl InsBehavior for Sf32x4Ins {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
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
}

pub mod un_plus_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.floatsupport.UnPlusIns.java`.
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::InsBehavior;

    /// UnPlus instruction behavior (Java `UnPlusIns`).
    pub struct UnPlusIns;

    impl InsBehavior for UnPlusIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::UnPlus,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::UnPlus,
                )
            })
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
