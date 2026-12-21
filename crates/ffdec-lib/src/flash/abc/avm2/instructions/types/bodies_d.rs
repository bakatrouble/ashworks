// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (convert_s_ins, convert_u_ins, instance_of_ins, is_type_ins, is_type_late_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod convert_s_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertSIns`.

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

    /// ConvertS instruction behavior (Java `ConvertSIns`).
    pub struct ConvertSIns;

    impl InsBehavior for ConvertSIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertS,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertS,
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
                    crate::graph::item_arena::alloc_current(value),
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
                .push(EcmaValue::Str(value.to_string_value()));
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
            Some(Box::new(TypeItem::string()))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertSIns {}
}

pub mod convert_u_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.ConvertUIns`.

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

    /// ConvertU instruction behavior (Java `ConvertUIns`).
    pub struct ConvertUIns;

    impl InsBehavior for ConvertUIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::ConvertU,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::ConvertU,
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
                    crate::graph::item_arena::alloc_current(value),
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
            lda.operand_stack.push(EcmaValue::Number(f64::from(
                value.to_int32().cast_unsigned(),
            )));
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
            Some(Box::new(TypeItem::uint()))
        }
    }

    impl crate::flash::abc::avm2::instructions::types::coerce_or_convert_type_ins::CoerceOrConvertTypeIns for ConvertUIns {}
}

pub mod instance_of_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.InstanceOfIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;

    /// InstanceOf instruction behavior (Java `InstanceOfIns`).
    pub struct InstanceOfIns;

    impl InsBehavior for InstanceOfIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::InstanceOf,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::InstanceOf,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (type_item, _type_item_ir) = ctx.pop_entry_required();
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(InstanceOfAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(value),
                    crate::graph::item_arena::alloc_current(type_item),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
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

pub mod is_type_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
    use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;

    /// IsType instruction behavior (Java `IsTypeIns`).
    pub struct IsTypeIns;

    impl InsBehavior for IsTypeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IsType,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IsType,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(IsTypeAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(value),
                    crate::graph::item_arena::alloc_current(Box::new(
                        FullMultinameAvm2Item::new_no_name(
                            false,
                            Some(ctx.ins_rc()),
                            ctx.line_start_instruction.clone(),
                            ctx.operand(0),
                            Some(ctx.local_data.constants_avm2.as_deref().map_or_else(
                                String::new,
                                |c| {
                                    c.multiname_get_name(
                                        ctx.operand(0),
                                        &ctx.local_data.used_deobfuscations,
                                        &[],
                                        true,
                                        true,
                                    )
                                },
                            )),
                        ),
                    )),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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

pub mod is_type_late_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.IsTypeLateIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::operations::is_type_avm2_item::IsTypeAvm2Item;

    /// IsTypeLate instruction behavior (Java `IsTypeLateIns`).
    pub struct IsTypeLateIns;

    impl InsBehavior for IsTypeLateIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::IsTypeLate,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::IsTypeLate,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (type_item, _type_item_ir) = ctx.pop_entry_required();
            let (value, _value_ir) = ctx.pop_entry_required();
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(IsTypeAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    crate::graph::item_arena::alloc_current(value),
                    crate::graph::item_arena::alloc_current(type_item),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            2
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
