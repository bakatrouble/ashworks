// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (dup_ins, pop_ins, pop_scope_ins, push_byte_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod pop_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::avm2_instructions::Pop;
    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::graph::mark_item::MarkItem;
    use crate::graph::model::any_item::AnyItem;
    use crate::graph::unit_arena::must_rc;

    /// Pop instruction behavior (Java `PopIns`).
    pub struct PopIns;

    impl InsBehavior for PopIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(Pop)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(Pop))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            // S3: pop the dual-carry entry (IR recorded
            // for the output flip; old item drives the
            // discard checks and output below).
            let (top, _top_ir) = ctx.pop_entry_required();
            let top_rc = must_rc(top);
            let any = top_rc.as_any();
            if any.downcast_ref::<AnyItem>().is_some()
                || any.downcast_ref::<MarkItem>().is_some()
                || any.downcast_ref::<FindPropertyAvm2Item>().is_some()
            {
                return;
            }
            ctx.stack.add_to_output(top);
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let _ = pop_operand(lda);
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
    }
}

pub mod pop_scope_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PopScopeIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PopScope;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
    use crate::flash::abc::avm2::model::with_object_avm2_item::WithObjectAvm2Item;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::item_arena::clone_id;
    use crate::graph::unit_arena::must_rc;

    /// Pop-scope instruction behavior (Java `PopScopeIns`).
    pub struct PopScopeIns;

    impl InsBehavior for PopScopeIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PopScope)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PopScope))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let Some(scope) = ctx.local_scope_stack.pop() else {
                return;
            };
            if let Some(with_object) = must_rc(scope).as_any().downcast_ref::<WithObjectAvm2Item>()
            {
                let inner_scope = clone_id(with_object.scope);
                ctx.stack
                    .add_to_output(alloc_current(Box::new(WithEndAvm2Item::new(
                        Some(ctx.ins_rc()),
                        ctx.line_start_instruction.clone(),
                        alloc_current(inner_scope),
                    ))));
            }
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            lda.scope_stack.pop();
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
            0
        }

        fn scope_stack_delta(
            &self,
            _ins: &Avm2Instruction,
            _abc: Option<&ash_abc_core::structured::Abc>,
        ) -> i32 {
            -1
        }
    }
}

pub mod push_byte_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushByteIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushByte;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::stack::push_integer_type_ins::PushIntegerTypeIns;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Push-byte instruction behavior (Java `PushByteIns`).
    pub struct PushByteIns;

    impl InsBehavior for PushByteIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushByte)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushByte))
        }

        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (byte)/(short) operand casts sign-extend the low bits"
        )]
        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                alloc_current(Box::new(IntegerValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    i32::from(ctx.operand(0) as i8),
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
                reason = "Java (byte) operand sign-extends"
            )]
            let value = ins.operands.first().copied().unwrap_or(0) as i8;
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

    impl PushIntegerTypeIns for PushByteIns {}
}
