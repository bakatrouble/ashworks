// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (push_null_ins, push_scope_ins, push_short_ins, push_string_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod push_null_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushNullIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;

    /// Push-null instruction behavior (Java `PushNullIns`).
    pub struct PushNullIns;

    impl InsBehavior for PushNullIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushNull,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushNull,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(NullAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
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
            lda.operand_stack.push(EcmaValue::Null);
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
    }
}

pub mod push_scope_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushScopeIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;
    use crate::graph::graph_target_item::GraphTargetItem;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    /// Push-scope instruction behavior (Java `PushScopeIns`).
    pub struct PushScopeIns;

    impl InsBehavior for PushScopeIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushScope,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushScope,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let top = ctx.pop_required();
            // Hack for catch inside catch (Java): unregister this
            // getlocal's usages from setLocalPosToGetLocalPos.
            if let Some(local_reg) = crate::graph::unit_arena::must_rc(top).as_any().downcast_ref::<crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item>()
                    && let Some(src) = local_reg.get_src()
                    && let Some(code) = &ctx.code
                    && let Ok(get_local_ip) = code.adr2pos(src.get_address())
                {
                    let mut usages = ctx.set_local_pos_to_get_local_pos.borrow_mut();
                    for set in usages.values_mut() {
                        set.remove(&get_local_ip);
                    }
                }
            ctx.local_scope_stack
                .push(crate::graph::item_arena::alloc_current(
                    crate::graph::item_arena::clone_id(top),
                ));
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let value = pop_operand(lda);
            lda.scope_stack.push(value);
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
            0
        }

        fn is_not_compile_time_supported(&self) -> bool {
            true
        }

        fn scope_stack_delta(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            1
        }
    }
}

pub mod push_short_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushShortIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;

    /// Push-short instruction behavior (Java `PushShortIns`).
    pub struct PushShortIns;

    impl InsBehavior for PushShortIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushShort,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushShort,
                )
            })
        }

        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (byte)/(short) operand casts sign-extend the low bits"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(IntegerValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    i32::from(ctx.operand(0) as i16),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "Java (short) operand sign-extends"
            )]
            let value = ins.operands.first().copied().unwrap_or(0) as i16;
            lda.operand_stack.push(EcmaValue::Number(f64::from(value)));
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
    }

    impl crate::flash::abc::avm2::instructions::stack::push_integer_type_ins::PushIntegerTypeIns
        for PushShortIns
    {
    }
}

pub mod push_string_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushStringIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;

    /// Push-string instruction behavior (Java `PushStringIns`).
    pub struct PushStringIns;

    impl InsBehavior for PushStringIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::PushString,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::PushString,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                crate::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    ctx.local_data
                        .constants_avm2
                        .as_deref()
                        .map_or_else(String::new, |c| c.get_string(ctx.operand(0))),
                ))),
                ctx.local_data,
                crate::ir::Dialect::As3,
            );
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
    }
}
