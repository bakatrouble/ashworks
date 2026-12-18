// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (convert_u_ins, instance_of_ins, is_type_ins, is_type_late_ins, type_of_ins) — FLEX-264 S5.
//! Each inline module is the former `types::<name>` file, bodies verbatim
//! with `super::` paths rewritten absolute. Enum dispatch in `behavior`.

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
            let value = ctx.pop_required();
            let target_type = self
                .target_type(ctx)
                .unwrap_or_else(|| crate::graph::type_item::TypeItem::unbounded_boxed());
            ctx.stack.push(Box::new(ConvertAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
                target_type,
            )));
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
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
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
            let type_item = ctx.pop_required();
            let value = ctx.pop_required();
            ctx.stack.push(Box::new(InstanceOfAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
                type_item,
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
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
            let value = ctx.pop_required();
            ctx.stack.push(Box::new(IsTypeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
                Box::new(FullMultinameAvm2Item::new_no_name(
                    false,
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    ctx.operand(0),
                    Some(
                        ctx.local_data
                            .constants_avm2
                            .as_deref()
                            .map_or_else(String::new, |c| {
                                c.multiname_get_name(
                                    ctx.operand(0),
                                    &ctx.local_data.used_deobfuscations,
                                    &[],
                                    true,
                                    true,
                                )
                            }),
                    ),
                )),
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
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
            let type_item = ctx.pop_required();
            let value = ctx.pop_required();
            ctx.stack.push(Box::new(IsTypeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
                type_item,
            )));
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            2
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod type_of_ins {
    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.types.TypeOfIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;

    /// TypeOf instruction behavior (Java `TypeOfIns`).
    pub struct TypeOfIns;

    impl InsBehavior for TypeOfIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::TypeOf,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::TypeOf,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let value = ctx.pop_required();
            ctx.stack.push(Box::new(TypeOfAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                value,
            )));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            let type_str = match value {
                EcmaValue::Undefined => "undefined",
                EcmaValue::Null
                | EcmaValue::Object(_)
                | EcmaValue::Array(_)
                | EcmaValue::NotCompileTime(_)
                | EcmaValue::Decimal(_) => "object",
                EcmaValue::Float4(_) => "float4",
                EcmaValue::Bool(_) => "boolean",
                EcmaValue::Number(_) => "number",
                EcmaValue::Str(_) => "string",
            };
            lda.operand_stack.push(EcmaValue::Str(type_str.to_string()));
            Ok(true)
        }

        fn stack_pop_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }

        fn stack_push_count(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&abc::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}
