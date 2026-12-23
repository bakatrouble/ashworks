// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (coerce_ins, coerce_o_ins, coerce_s_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod coerce_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException;
    use crate::flash::abc::avm2::instructions::avm2_instructions::Coerce;
    use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;
    use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::type_item::TypeItem;

    /// Coerce instruction behavior (Java `CoerceIns`).
    pub struct CoerceIns;

    impl InsBehavior for CoerceIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Coerce)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Coerce))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(TypeItem::unbounded_boxed);
            ctx.stack.push_auto(
                alloc_current(Box::new(CoerceAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    value,
                    target_type,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            if constants
                .get_multiname(ins.operands.first().copied().unwrap_or(0))
                .is_none()
            {
                return Err(Avm2TypeErrorException::new(1034, lda.is_debug()).base);
            }
            let mut value = pop_operand(lda);
            if matches!(value, EcmaValue::Undefined) {
                value = EcmaValue::Null;
            }
            match value {
                EcmaValue::Number(_)
                | EcmaValue::Bool(_)
                | EcmaValue::Object(_)
                | EcmaValue::Array(_) => {
                    lda.operand_stack
                        .push(EcmaValue::Str(value.to_string_value()));
                }
                // Java CoerceIns OBJECT arm pushes the value
                // unchanged; NotCompileTime's EcmaType is OBJECT.
                // Decimal128's EcmaType is OBJECT (push arm);
                // Float4 is FLOAT4 -> Java default throw arm.
                EcmaValue::Null
                | EcmaValue::Str(_)
                | EcmaValue::NotCompileTime(_)
                | EcmaValue::Decimal(_) => {
                    lda.operand_stack.push(value);
                }
                EcmaValue::Undefined | EcmaValue::Float4(_) => {
                    return Err(Avm2TypeErrorException::new(1034, lda.is_debug()).base);
                }
            }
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

        fn target_type(&self, ctx: &InsTranslateCtx) -> Option<ItemId> {
            let constants = ctx.local_data.shared.constants_avm2.as_deref()?;
            multiname_to_type(
                constants,
                &ctx.local_data.state.used_deobfuscations,
                ctx.operand(0),
            )
        }
    }

    impl CoerceOrConvertTypeIns for CoerceIns {}
}

pub mod coerce_o_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceOIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::graph::type_item::TypeItem;

    use crate::flash::abc::avm2::instructions::avm2_instructions::CoerceO;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;
    use crate::graph::dotted_chain::DottedChain;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CoerceO instruction behavior (no translate override in Java) (Java `CoerceOIns`).
    pub struct CoerceOIns;

    impl InsBehavior for CoerceOIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CoerceO)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CoerceO))
        }

        fn translate(&self, _ctx: &mut InsTranslateCtx) {
            // Java CoerceOIns has no translate override:
            // the value stays on the stack untouched.
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let mut value = pop_operand(lda);
            if matches!(value, EcmaValue::Undefined) {
                value = EcmaValue::Null;
            }
            lda.operand_stack.push(value);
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<ItemId> {
            Some(alloc_current(Box::new(TypeItem::from_chain(
                DottedChain::object(),
            ))))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceOIns {}
}

pub mod coerce_s_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.CoerceSIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::graph::type_item::TypeItem;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::instructions::avm2_instructions::CoerceS;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns;
    use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
    use crate::graph::item_arena::ItemId;
    use crate::graph::item_arena::alloc_current;

    /// CoerceS instruction behavior (Java `CoerceSIns`).
    pub struct CoerceSIns;

    impl InsBehavior for CoerceSIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(CoerceS)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(CoerceS))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(TypeItem::unbounded_boxed);
            ctx.stack.push_auto(
                alloc_current(Box::new(CoerceAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    value,
                    target_type,
                ))),
                &ctx.local_data.shared,
                &ctx.local_data.state,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let mut value = pop_operand(lda);
            if matches!(value, EcmaValue::Undefined) {
                value = EcmaValue::Null;
            }
            if matches!(value, EcmaValue::Null) {
                lda.operand_stack.push(value);
            } else {
                lda.operand_stack
                    .push(EcmaValue::Str(value.to_string_value()));
            }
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

        fn target_type(&self, _ctx: &InsTranslateCtx) -> Option<ItemId> {
            Some(alloc_current(Box::new(TypeItem::string())))
        }
    }

    impl CoerceOrConvertTypeIns for CoerceSIns {}
}
