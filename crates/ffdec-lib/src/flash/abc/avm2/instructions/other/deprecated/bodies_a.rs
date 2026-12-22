// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (coerce_b_ins, coerce_d_ins, coerce_i_ins, coerce_u_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod coerce_b_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.deprecated.CoerceBIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;

    use crate::graph::type_item::TypeItem;

    /// CoerceBIns instruction behavior (Java `CoerceBIns`).
    pub struct CoerceBIns;

    impl InsBehavior for CoerceBIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceB,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CoerceB,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda).to_boolean();
            lda.operand_stack.push(EcmaValue::Bool(value));
            Ok(true)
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<crate::graph::item_arena::ItemId> {
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::boolean(),
            )))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceBIns {}
}

pub mod coerce_d_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.deprecated.CoerceDIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;

    use crate::graph::type_item::TypeItem;

    /// CoerceDIns instruction behavior (Java `CoerceDIns`).
    pub struct CoerceDIns;

    impl InsBehavior for CoerceDIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceD,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CoerceD,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda).to_number();
            lda.operand_stack.push(EcmaValue::Number(value));
            Ok(true)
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<crate::graph::item_arena::ItemId> {
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::number(),
            )))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceDIns {}
}

pub mod coerce_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.deprecated.CoerceIIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;

    use crate::graph::type_item::TypeItem;

    /// CoerceIIns instruction behavior (Java `CoerceIIns`).
    pub struct CoerceIIns;

    impl InsBehavior for CoerceIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CoerceI,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = f64::from(pop_operand(lda).to_int32());
            lda.operand_stack.push(EcmaValue::Number(value));
            Ok(true)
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<crate::graph::item_arena::ItemId> {
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::int(),
            )))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceIIns {}
}

pub mod coerce_u_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.other.deprecated.CoerceUIns.java`.
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;

    use crate::flash::abc::avm2::instructions::ins_behavior::pop_operand;

    use crate::flash::EcmaValue;

    use crate::graph::type_item::TypeItem;

    /// CoerceUIns instruction behavior (Java `CoerceUIns`).
    pub struct CoerceUIns;

    impl InsBehavior for CoerceUIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::CoerceU,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::CoerceU,
                )
            })
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = f64::from(pop_operand(lda).to_int32().cast_unsigned());
            lda.operand_stack.push(EcmaValue::Number(value));
            Ok(true)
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<crate::graph::item_arena::ItemId> {
            Some(crate::graph::item_arena::alloc_current(Box::new(
                TypeItem::uint(),
            )))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceUIns {}
}
