// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (push_double_ins, push_false_ins, push_int_ins, push_namespace_ins, push_nan_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod push_double_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushDoubleIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushDouble;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Push-double instruction behavior (Java `PushDoubleIns`).
    pub struct PushDoubleIns;

    impl InsBehavior for PushDoubleIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushDouble)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushDouble))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                alloc_current(Box::new(DoubleValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    ctx.local_data
                        .shared
                        .constants_avm2
                        .as_deref()
                        .map_or(0.0, |c| c.get_double(ctx.operand(0))),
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

pub mod push_false_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushFalseIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
    use crate::flash::abc::avm2::instructions::avm2_instructions::PushFalse;
    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::graph::item_arena::alloc_current;
    use crate::graph::model::false_item::FalseItem;
    use crate::graph::unit_arena::alloc_source_current;

    /// Push-false instruction behavior (Java `PushFalseIns`).
    pub struct PushFalseIns;

    impl InsBehavior for PushFalseIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushFalse)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushFalse))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                alloc_current(Box::new(FalseItem::new(
                    Some(Avm2GraphTargetDialect::instance()),
                    Some(alloc_source_current(ctx.ins_rc())),
                    ctx.line_start_instruction
                        .clone()
                        .map(|ins| alloc_source_current(ins)),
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
            lda.operand_stack.push(EcmaValue::Bool(false));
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

pub mod push_int_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushIntIns`.

    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushInt;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::instructions::stack::push_integer_type_ins::PushIntegerTypeIns;
    use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Push-int instruction behavior (Java `PushIntIns`).
    pub struct PushIntIns;

    impl InsBehavior for PushIntIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushInt)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushInt))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                alloc_current(Box::new(IntegerValueAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    ctx.local_data
                        .shared
                        .constants_avm2
                        .as_deref()
                        .map_or(0, |c| c.get_int(ctx.operand(0))),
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

    impl PushIntegerTypeIns for PushIntIns {}
}

pub mod push_namespace_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushNamespaceIns`.

    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushNamespace;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::name_space_avm2_item::NameSpaceAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Push-namespace instruction behavior (Java `PushNamespaceIns`).
    pub struct PushNamespaceIns;

    impl InsBehavior for PushNamespaceIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushNamespace)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushNamespace))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack
                .push(alloc_current(Box::new(NameSpaceAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    ctx.operand(0),
                ))));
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

pub mod push_nan_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.stack.PushNanIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{InsBehavior, InsTranslateCtx};

    use crate::flash::abc::avm2::instructions::avm2_instructions::PushNan;
    use crate::flash::abc::avm2::instructions::instruction_set_at;
    use crate::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
    use crate::graph::item_arena::alloc_current;

    /// Push-NaN instruction behavior (Java `PushNanIns`).
    pub struct PushNanIns;

    impl InsBehavior for PushNanIns {
        fn definition(&self) -> InstructionDefinition {
            instruction_set_at(PushNan)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(PushNan))
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            ctx.stack.push_auto(
                alloc_current(Box::new(NanAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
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
            lda.operand_stack.push(EcmaValue::Number(f64::NAN));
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
