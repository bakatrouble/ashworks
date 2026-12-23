// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (multiply_p_ins, negate_p_ins, push_decimal_ins, push_dnan_ins, subtract_p_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod multiply_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.MultiplyPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::MultiplyP;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// MultiplyPIns instruction behavior (Java `MultiplyPIns`).
    pub struct MultiplyPIns;

    impl InsBehavior for MultiplyPIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(MultiplyP)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(MultiplyP))
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(alloc_current(Box::new(MultiplyAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            ))));
        }
    }
}

pub mod negate_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.NegatePIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::NegateP;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// NegatePIns instruction behavior (Java `NegatePIns`).
    pub struct NegatePIns;

    impl InsBehavior for NegatePIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(NegateP)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(NegateP))
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx.pop_required();
            ctx.stack.push(alloc_current(Box::new(NegAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
            ))));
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

pub mod push_decimal_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.PushDecimalIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushDecimal;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::decimal_value_avm2_item::DecimalValueAvm2Item;
    use crate::flash::abc::types::decimal128::Decimal128;
    use crate::graph::item_arena::alloc_current;

    /// PushDecimal instruction behavior (Java
    /// `PushDecimalIns`).
    pub struct PushDecimalIns;

    impl InsBehavior for PushDecimalIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushDecimal)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushDecimal))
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
            lda.operand_stack.push(ins.get_param(constants, 0));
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
                .shared
                .constants_avm2
                .as_ref()
                .map_or_else(Decimal128::zero, |constants| {
                    constants.get_decimal128(ctx.operand(0))
                });
            ctx.stack
                .push(alloc_current(Box::new(DecimalValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    value,
                ))));
        }
    }
}

pub mod push_dnan_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.PushDNanIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushDNan;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// PushDNan instruction behavior (Java `PushDNanIns`).
    pub struct PushDNanIns;

    impl InsBehavior for PushDNanIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushDNan)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushDNan))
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
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            // Java pushes Decimal128.NaN (no port EcmaValue
            // variant); the numeric NaN is the stand-in.
            lda.operand_stack
                .push(crate::flash::EcmaValue::Number(f64::NAN));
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
            ctx.stack.push(alloc_current(Box::new(DNanAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
            ))));
        }
    }
}

pub mod subtract_p_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.decimalsupport.SubtractPIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_verify_error_exception::Avm2VerifyErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::verify_no_flash_player;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::SubtractP;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// SubtractPIns instruction behavior (Java `SubtractPIns`).
    pub struct SubtractPIns;

    impl InsBehavior for SubtractPIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(SubtractP)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(SubtractP))
        }

        fn verify(
            &self,
            lda: &LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<(), Avm2VerifyErrorException> {
            verify_no_flash_player(&self.definition(), lda, constants, ins)
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let v2 = ctx.pop_required();
            let v1 = ctx.pop_required();
            ctx.stack.push(alloc_current(Box::new(SubtractAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                v1,
                v2,
            ))));
        }
    }
}
