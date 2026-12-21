// SPDX-License-Identifier: LGPL-3.0-or-later
//! Grouped InsBehavior bodies (add_i_ins, add_ins, decrement_i_ins, decrement_ins) — .
//! Each inline module is the former per-class file; enum dispatch in `behavior`.

pub mod add_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.AddIIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;

    /// Add-int instruction behavior (Java `AddIIns`).
    pub struct AddIIns;

    impl InsBehavior for AddIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::AddI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::AddI,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = AddAvm2Item::new(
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
                crate::ir::BinOp::Add,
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
            let right = pop_operand(lda).to_int32();
            let left = pop_operand(lda).to_int32();
            lda.operand_stack
                .push(EcmaValue::Number(f64::from(left.wrapping_add(right))));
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

pub mod add_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.AddIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;

    /// Add instruction behavior (Java `AddIns`).
    pub struct AddIns;

    impl InsBehavior for AddIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Add,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Add,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (v2, right_ir) = ctx.pop_entry_required();
            let (v1, left_ir) = ctx.pop_entry_required();
            let old_item = AddAvm2Item::new(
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
                crate::ir::BinOp::Add,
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
            // Java AddIns.execute (AddIns.java:47-59): both
            // operands pass through EcmaScript.toPrimitive(x, "")
            // (objects become their toString form) before the
            // string/numeric branch.
            let right = crate::flash::ecma::ecma_script::to_primitive(&pop_operand(lda), "");
            let left = crate::flash::ecma::ecma_script::to_primitive(&pop_operand(lda), "");
            if matches!(left, EcmaValue::Str(_)) || matches!(right, EcmaValue::Str(_)) {
                lda.operand_stack.push(EcmaValue::Str(format!(
                    "{}{}",
                    left.to_string_value(),
                    right.to_string_value()
                )));
            } else {
                lda.operand_stack.push(EcmaValue::Number(
                    crate::flash::ecma::ecma_script::to_number(&left)
                        + crate::flash::ecma::ecma_script::to_number(&right),
                ));
            }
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

pub mod decrement_i_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.DecrementIIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;

    /// Decrement-int instruction behavior (Java `DecrementIIns`).
    pub struct DecrementIIns;

    impl InsBehavior for DecrementIIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::DecrementI,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::DecrementI,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (object, operand_ir) = ctx.pop_entry_required();
            ctx.push_inc_amt_auto(
                false,
                operand_ir,
                crate::graph::item_arena::alloc_current(Box::new(DecrementAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(object),
                    )),
                ))),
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
                value.to_int32().wrapping_sub(1),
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
    }
}

pub mod decrement_ins {

    // SPDX-License-Identifier: LGPL-3.0-or-later
    //! Port of
    //! `com.jpexs.decompiler.flash.abc.avm2.instructions.arithmetic.DecrementIns`.

    use crate::flash::EcmaValue;
    use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use crate::flash::abc::avm2::exceptions::avm2_execution_exception::Avm2ExecutionException;
    use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
    use crate::flash::abc::avm2::local_data_area::LocalDataArea;

    use crate::flash::abc::avm2::instructions::ins_behavior::{
        InsBehavior, InsTranslateCtx, pop_operand,
    };
    use crate::flash::abc::avm2::model::decrement_avm2_item::DecrementAvm2Item;

    /// Decrement instruction behavior (Java `DecrementIns`).
    pub struct DecrementIns;

    impl InsBehavior for DecrementIns {
        fn definition(&self) -> InstructionDefinition {
            crate::flash::abc::avm2::instructions::instruction_set_at(
                crate::flash::abc::avm2::instructions::avm2_instructions::Decrement,
            )
            .cloned()
            .unwrap_or_else(|| {
                InstructionDefinition::unknown(
                    crate::flash::abc::avm2::instructions::avm2_instructions::Decrement,
                )
            })
        }

        fn translate(&self, ctx: &mut InsTranslateCtx) {
            let (object, operand_ir) = ctx.pop_entry_required();
            ctx.push_inc_amt_auto(
                false,
                operand_ir,
                crate::graph::item_arena::alloc_current(Box::new(DecrementAvm2Item::new(
                    Some(ctx.ins_rc()),
                    ctx.line_start_instruction.clone(),
                    Some(crate::graph::item_arena::alloc_current(
                        crate::graph::item_arena::clone_id(object),
                    )),
                ))),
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
                .push(EcmaValue::Number(value.to_number() - 1.0));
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
    }
}
