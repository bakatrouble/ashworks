// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (convert_b_ins, convert_d_ins, convert_i_ins, convert_o_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod convert_b_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertBIns`.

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

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

    /// ConvertB instruction behavior (Java `ConvertBIns`).
    pub struct ConvertBIns;

    impl InsBehavior for ConvertBIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertB,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertB,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(target_type),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            lda.operand_stack.push(EcmaValue::Bool(value.to_boolean()));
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

        fn target_type(
            &self,
            _ctx: &InsTranslateCtx,
        ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
            Some(Box::new(TypeItem::boolean()))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertBIns {}
}

pub mod convert_d_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertDIns`.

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

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

    /// ConvertD instruction behavior (Java `ConvertDIns`).
    pub struct ConvertDIns;

    impl InsBehavior for ConvertDIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertD,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertD,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(target_type),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            lda.operand_stack.push(EcmaValue::Number(value.to_number()));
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

        fn target_type(
            &self,
            _ctx: &InsTranslateCtx,
        ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
            Some(Box::new(TypeItem::number()))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertDIns {}
}

pub mod convert_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertIIns`.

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

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

    /// ConvertI instruction behavior (Java `ConvertIIns`).
    pub struct ConvertIIns;

    impl InsBehavior for ConvertIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertI,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(target_type),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            lda.operand_stack
                .push(EcmaValue::Number(f64::from(value.to_int32())));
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

        fn target_type(
            &self,
            _ctx: &InsTranslateCtx,
        ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
            Some(Box::new(TypeItem::int()))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertIIns {}
}

pub mod convert_o_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertOIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::graph::type_item::TypeItem;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;

    /// ConvertO instruction behavior (Java `ConvertOIns`).
    pub struct ConvertOIns;

    impl InsBehavior for ConvertOIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertO,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertO,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(ConvertAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                        value,
                    )),
                    crate::graph::item_arena::alloc_current(target_type),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let obj = lda
                .operand_stack
                .last()
                .cloned()
                .unwrap_or(EcmaValue::Undefined);
            if matches!(obj, EcmaValue::Null) {
                return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1009, lda.is_debug()).base);
            }
            if matches!(obj, EcmaValue::Undefined) {
                return Err(crate::flash::abc::avm2::exceptions::avm2_type_error_exception::Avm2TypeErrorException::new(1010, lda.is_debug()).base);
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

        fn target_type(
            &self,
            _ctx: &InsTranslateCtx,
        ) -> Option<Box<dyn crate::graph::graph_target_item::GraphTargetItem>> {
            Some(Box::new(TypeItem::from_chain(
                crate::graph::dotted_chain::DottedChain::object(),
            )))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertOIns {}
}
