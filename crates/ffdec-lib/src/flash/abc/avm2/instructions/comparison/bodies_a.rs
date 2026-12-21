// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (equals_ins, greater_equals_ins, greater_than_ins, less_equals_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod equals_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.EqualsIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;

    /// Equals instruction behavior (Java `EqualsIns`).
    pub struct EqualsIns;

    impl InsBehavior for EqualsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Equals,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Equals,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = EqAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
            );
            let (coerce_left, coerce_right) = (
                old_item.binary_base().coerce_left.clone(),
                old_item.binary_base().coerce_right.clone(),
            );
            ctx.push_binary_ir(
                crate::ir::BinOp::Eq,
                left_ir,
                right_ir,
                coerce_left,
                coerce_right,
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            lda.operand_stack
                .push(EcmaValue::Bool(crate::flash::ecma::ecma_equals(
                    &right, &left,
                )));
            Ok(true)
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

pub mod greater_equals_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.GreaterEqualsIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;

    /// GreaterEqualsIns instruction behavior (Java `GreaterEqualsIns`).
    pub struct GreaterEqualsIns;

    impl InsBehavior for GreaterEqualsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GreaterEquals,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GreaterEquals,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = GeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
            );
            let (coerce_left, coerce_right) = (
                old_item.binary_base().coerce_left.clone(),
                old_item.binary_base().coerce_right.clone(),
            );
            ctx.push_binary_ir(
                crate::ir::BinOp::Ge,
                left_ir,
                right_ir,
                coerce_left,
                coerce_right,
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            lda.operand_stack
                .push(EcmaValue::Bool(cmp.is_some_and(|c| c != -1)));
            Ok(true)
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

pub mod greater_than_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.GreaterThanIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;

    /// GreaterThanIns instruction behavior (Java `GreaterThanIns`).
    pub struct GreaterThanIns;

    impl InsBehavior for GreaterThanIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::GreaterThan,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::GreaterThan,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = GtAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
            );
            let (coerce_left, coerce_right) = (
                old_item.binary_base().coerce_left.clone(),
                old_item.binary_base().coerce_right.clone(),
            );
            ctx.push_binary_ir(
                crate::ir::BinOp::Gt,
                left_ir,
                right_ir,
                coerce_left,
                coerce_right,
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            lda.operand_stack.push(EcmaValue::Bool(cmp == Some(1)));
            Ok(true)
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

pub mod less_equals_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.LessEqualsIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;

    /// LessEqualsIns instruction behavior (Java `LessEqualsIns`).
    pub struct LessEqualsIns;

    impl InsBehavior for LessEqualsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::LessEquals,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::LessEquals,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = LeAvm2Item::new(
                Some(ctx.ins_rc()),
                ctx.line_start_instruction.clone(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v1)),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(v2)),
            );
            let (coerce_left, coerce_right) = (
                old_item.binary_base().coerce_left.clone(),
                old_item.binary_base().coerce_right.clone(),
            );
            ctx.push_binary_ir(
                crate::ir::BinOp::Le,
                left_ir,
                right_ir,
                coerce_left,
                coerce_right,
                crate::graph::item_arena::alloc_current(Box::new(old_item)),
            );
        }

        fn execute(
            &self,
            lda: &mut LocalDataArea,
            _constants: &Avm2ConstantPool,
            _ins: &Avm2Instruction,
        ) -> Result<bool, Avm2ExecutionException> {
            let right = pop_operand(lda);
            let left = pop_operand(lda);
            let cmp = crate::flash::ecma::ecma_compare(&left, &right);
            lda.operand_stack
                .push(EcmaValue::Bool(cmp.is_some_and(|c| c != 1)));
            Ok(true)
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
