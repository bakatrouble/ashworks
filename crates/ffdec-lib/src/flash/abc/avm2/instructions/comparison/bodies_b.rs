// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (less_than_ins, strict_equals_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod less_than_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.LessThanIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;

    /// LessThanIns instruction behavior (Java `LessThanIns`).
    pub struct LessThanIns;

    impl InsBehavior for LessThanIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::LessThan,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::LessThan,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = LtAvm2Item::new(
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
                crate::ir::BinOp::Lt,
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
            lda.operand_stack.push(EcmaValue::Bool(cmp == Some(-1)));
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

pub mod strict_equals_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.comparison.StrictEqualsIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };

    use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;

    /// Strict-equals instruction behavior (Java `StrictEqualsIns`).
    pub struct StrictEqualsIns;

    impl InsBehavior for StrictEqualsIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::StrictEquals,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::StrictEquals,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = StrictEqAvm2Item::new(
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
                crate::ir::BinOp::StrictEq,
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
                .push(EcmaValue::Bool(crate::flash::ecma::ecma_strict_equals(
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
